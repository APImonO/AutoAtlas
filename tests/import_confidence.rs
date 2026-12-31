//! T1-1 import confidence: code mask classification, `ImportRef.confidence`,
//! confidence-tiered unresolved-import gate policy and backward compatibility.
//!
//! Old JSON without `confidence` must deserialize as `High`; old configs
//! without `gates.unresolvedImportConfidence` must keep the legacy behaviour
//! for High-confidence unresolved imports (block) while Medium/Low hits become
//! advisory by default.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use autoatlas::adapters::clike::CCppAdapter;
use autoatlas::adapters::csharp::CsharpAdapter;
use autoatlas::adapters::go::GoAdapter;
use autoatlas::adapters::jvm::JvmAdapter;
use autoatlas::adapters::python::PythonAdapter;
use autoatlas::adapters::rustlang::RustAdapter;
use autoatlas::adapters::typescript::TypeScriptAdapter;
use autoatlas::adapters::LanguageAdapter;
use autoatlas::analyze::analyze_repo;
use autoatlas::assess::assess_repo;
use autoatlas::config::{config_template, load_config, Config};
use autoatlas::model::{
    AnalysisResult, Assessment, Finding, GateSummary, ImportConfidence, ImportKind, ImportRef,
    SourceFile,
};

// ---------------------------------------------------------------------------
// Fixture helpers
// ---------------------------------------------------------------------------

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for (rel, content) in files {
        write_file(tmp.path(), rel, content);
    }
    tmp
}

fn repo_with_config(files: &[(&str, &str)], yaml: &str) -> tempfile::TempDir {
    let tmp = repo(files);
    write_file(tmp.path(), ".autoatlas/quality.yaml", yaml);
    tmp
}

fn analyze(tmp: &tempfile::TempDir) -> AnalysisResult {
    let cfg = load_config(tmp.path()).unwrap();
    analyze_repo(tmp.path(), &cfg, Some("2026-01-01T00:00:00Z".into())).unwrap()
}

fn assess(tmp: &tempfile::TempDir) -> Assessment {
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze(tmp);
    assess_repo(tmp.path(), &a, &cfg, None, Some("2026-01-01T00:00:00Z".into())).unwrap()
}

fn file<'a>(a: &'a AnalysisResult, path: &str) -> &'a SourceFile {
    a.project_map
        .files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| {
            panic!(
                "missing source file {path}; analyzed: {:?}",
                a.project_map
                    .files
                    .iter()
                    .map(|f| &f.path)
                    .collect::<Vec<_>>()
            )
        })
}

fn import<'a>(a: &'a AnalysisResult, from: &str, spec: &str) -> &'a ImportRef {
    file(a, from)
        .imports
        .iter()
        .find(|i| i.specifier == spec)
        .unwrap_or_else(|| {
            panic!(
                "{from}: missing import {spec:?}; got {:?}",
                file(a, from)
                    .imports
                    .iter()
                    .map(|i| (&i.specifier, i.confidence, i.kind.clone()))
                    .collect::<Vec<_>>()
            )
        })
}

fn unresolved_findings(a: &Assessment) -> Vec<&Finding> {
    a.findings
        .iter()
        .filter(|f| f.rule_id == "unresolvedImport")
        .collect()
}

fn gate_row<'a>(a: &'a Assessment, id: &str) -> &'a GateSummary {
    a.gates
        .iter()
        .find(|g| g.id == id)
        .unwrap_or_else(|| panic!("missing gate row {id}"))
}

fn atlas(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atlas"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("run atlas binary")
}

const CONF_WARN_YAML: &str = "schemaVersion: \"0.2\"\ngates:\n  unresolvedImportConfidence: warn\n";
const CONF_BLOCK_YAML: &str = "schemaVersion: \"0.2\"\ngates:\n  unresolvedImportConfidence: block\n";
const CONF_OFF_YAML: &str = "schemaVersion: \"0.2\"\ngates:\n  unresolvedImportConfidence: off\n";

/// A code-region `require(...)` whose relative target does not exist.
/// The call starts in code, so it is a Medium-confidence Unresolved import.
const MEDIUM_TS: &str = "export const load = () => require('./missing-dynamic');\n";

/// A static import whose relative target does not exist. High-confidence.
const HIGH_TS: &str = "import './missing-static';\n";

// ---------------------------------------------------------------------------
// 1. JSON / model compatibility
// ---------------------------------------------------------------------------

#[test]
fn old_import_json_defaults_to_high_and_confidence_roundtrips() {
    assert_eq!(ImportConfidence::default(), ImportConfidence::High);

    // Legacy project.map.json entry: no `confidence` key at all.
    let legacy = r#"{"specifier":"./ghost","line":3,"kind":"unresolved","language":"typescript"}"#;
    let parsed: ImportRef = serde_json::from_str(legacy).expect("legacy import JSON must parse");
    assert_eq!(parsed.confidence, ImportConfidence::High, "missing confidence must default to High");
    assert_eq!(parsed.kind, ImportKind::Unresolved);
    assert_eq!(parsed.resolved, None);
    assert_eq!(parsed.package, None);

    // Serialization always carries the additive `confidence` field in snake_case.
    let value = serde_json::to_value(&parsed).unwrap();
    assert_eq!(value["confidence"], "high");
    assert_eq!(value["specifier"], "./ghost");
    assert_eq!(value["language"], "typescript");

    for (conf, text) in [
        (ImportConfidence::High, "high"),
        (ImportConfidence::Medium, "medium"),
        (ImportConfidence::Low, "low"),
    ] {
        let mut r = parsed.clone();
        r.confidence = conf;
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["confidence"], text);
        let back: ImportRef = serde_json::from_value(v).unwrap();
        assert_eq!(back.confidence, conf);
        assert_eq!(conf.as_label(), text);
    }
}

#[test]
fn config_defaults_and_template_document_confidence_policy() {
    let d = Config::default();
    // Hard invariant: legacy gate defaults are unchanged.
    assert_eq!(d.gates.cycles, "block");
    assert_eq!(d.gates.boundary, "block");
    assert_eq!(d.gates.unresolved_import, "block");
    assert_eq!(d.gates.large_file, "warn");
    assert_eq!(d.gates.secret, "block");
    assert_eq!(d.gates.module_without_tests, "off");
    // New key: default warn; reachable via gate_mode as well.
    assert_eq!(d.gates.unresolved_import_confidence, "warn");
    assert_eq!(d.gate_mode("unresolvedImport"), "block");
    assert_eq!(d.gate_mode("unresolvedImportConfidence"), "warn");

    let tpl = config_template();
    assert!(tpl.contains("unresolvedImportConfidence: warn"), "template must document the new key:\n{tpl}");
    assert!(tpl.contains("unresolvedImport: block"), "template must keep the legacy gate:\n{tpl}");
    let parsed: Config = serde_yaml::from_str(tpl).expect("config template must parse");
    assert_eq!(parsed.gates.unresolved_import, "block");
    assert_eq!(parsed.gates.unresolved_import_confidence, "warn");

    // Old YAML without the new key: legacy gates intact, confidence policy defaults to warn.
    let old: Config = serde_yaml::from_str("schemaVersion: \"0.2\"\ngates:\n  unresolvedImport: block\n").unwrap();
    assert_eq!(old.gates.unresolved_import, "block");
    assert_eq!(old.gates.unresolved_import_confidence, "warn");
    let sparse: Config = serde_yaml::from_str("schemaVersion: \"0.2\"\ngates:\n  cycles: off\n").unwrap();
    assert_eq!(sparse.gates.cycles, "off");
    assert_eq!(sparse.gates.unresolved_import, "block");
    assert_eq!(sparse.gates.unresolved_import_confidence, "warn");

    // Explicit values load as written.
    for (yaml, expected) in [
        (CONF_WARN_YAML, "warn"),
        (CONF_BLOCK_YAML, "block"),
        (CONF_OFF_YAML, "off"),
    ] {
        let c: Config = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(c.gates.unresolved_import_confidence, expected);
        assert_eq!(c.gates.unresolved_import, "block", "explicit confidence policy must not change the legacy key");
    }
}

// ---------------------------------------------------------------------------
// 2. Adapter confidence classification
// ---------------------------------------------------------------------------

#[test]
fn typescript_static_imports_are_high_and_dynamic_forms_are_medium() {
    let src = r#"
import { a } from "./real";
export { b } from "./real";
export * from "./real";
// import x from "./ghost-line";
/*
import y from "./ghost-block";
require("./ghost-comment");
*/
const ghost1 = "require('./ghost-string')";
const ghost2 = `import z from './ghost-template';
require('./ghost-template2');
`;
const lazy = () => import("./real");
const cjs = () => require("fs");
"#;
    let parsed = TypeScriptAdapter.analyze("src/app.ts", src);
    let all: Vec<(&str, ImportConfidence)> =
        parsed.imports.iter().map(|i| (i.specifier.as_str(), i.confidence)).collect();
    assert!(
        all.iter().all(|(s, _)| !s.contains("ghost")),
        "fake imports from comments/strings/templates leaked: {all:?}"
    );
    assert!(
        parsed.imports.iter().all(|i| i.specifier != "./ghost-line"
            && i.specifier != "./ghost-block"
            && i.specifier != "./ghost-comment"
            && i.specifier != "./ghost-string"
            && i.specifier != "./ghost-template"
            && i.specifier != "./ghost-template2"),
        "a ghost import survived: {all:?}"
    );

    let high_real: Vec<_> = parsed
        .imports
        .iter()
        .filter(|i| i.specifier == "./real" && i.confidence == ImportConfidence::High)
        .collect();
    assert_eq!(high_real.len(), 3, "import / export-from / export * must all stay High: {all:?}");
    let medium_real: Vec<_> = parsed
        .imports
        .iter()
        .filter(|i| i.specifier == "./real" && i.confidence == ImportConfidence::Medium)
        .collect();
    assert_eq!(medium_real.len(), 1, "import(\"./real\") must be Medium: {all:?}");
    let fs_imp = import_from_parsed(&parsed.imports, "fs");
    assert_eq!(fs_imp.confidence, ImportConfidence::Medium, "require(\"fs\") must be Medium");
    assert_eq!(parsed.imports.len(), 5, "only real imports remain: {all:?}");
}

fn import_from_parsed<'a>(
    imports: &'a [autoatlas::adapters::RawImport],
    spec: &str,
) -> &'a autoatlas::adapters::RawImport {
    imports
        .iter()
        .find(|i| i.specifier == spec)
        .unwrap_or_else(|| panic!("missing specifier {spec}"))
}

#[test]
fn typescript_dynamic_internal_imports_stay_medium_and_keep_graph_edges() {
    let tmp = repo(&[
        ("lib/real.ts", "export const real = 1;\n"),
        (
            "src/app.ts",
            "import { real } from '../lib/real';\nexport const lazy = () => import('../lib/real');\nexport const cjs = () => require('../lib/real');\n",
        ),
    ]);
    let a = analyze(&tmp);
    let imports = &file(&a, "src/app.ts").imports;
    assert_eq!(imports.len(), 3, "one static, one dynamic import(), one require(): {imports:?}");
    // sorted by (line, specifier): static first, then dynamic, then require
    assert_eq!(imports[0].confidence, ImportConfidence::High);
    assert_eq!(imports[0].kind, ImportKind::Internal);
    assert_eq!(imports[0].resolved.as_deref(), Some("lib/real.ts"));
    for imp in &imports[1..] {
        assert_eq!(imp.confidence, ImportConfidence::Medium, "dynamic form should be Medium: {imp:?}");
        assert_eq!(imp.kind, ImportKind::Internal, "dynamic forms still resolve: {imp:?}");
        assert_eq!(imp.resolved.as_deref(), Some("lib/real.ts"));
    }
    // Internal edges are kept regardless of Medium confidence.
    assert!(
        a.graph
            .edges
            .iter()
            .any(|e| e.from == "mod:src" && e.to == "mod:lib" && e.count == 3),
        "expected one src -> lib edge with count 3, got: {:?}",
        a.graph.edges
    );
}

#[test]
fn python_docstring_fake_imports_are_dropped_and_real_imports_stay_high() {
    let tmp = repo(&[
        ("pkg/__init__.py", ""),
        ("pkg/real.py", "def thing():\n    return 1\n"),
        (
            "pkg/app.py",
            "'''\nfrom .ghost import Ghost\nimport ghost_docstring\n'''\n# from .ghost2 import Ghost2\n\"\"\"\nfrom .ghost3 import Ghost3\n\"\"\"\nfrom .real import thing\nimport os\n",
        ),
    ]);
    let a = analyze(&tmp);
    let imports = &file(&a, "pkg/app.py").imports;
    let specs: Vec<(&str, ImportConfidence, ImportKind)> =
        imports.iter().map(|i| (i.specifier.as_str(), i.confidence, i.kind.clone())).collect();
    assert_eq!(
        specs,
        vec![
            (".real", ImportConfidence::High, ImportKind::Internal),
            ("os", ImportConfidence::High, ImportKind::Builtin),
        ],
        "docstring/comment fakes must be dropped; real imports stay High in order: {specs:?}"
    );
    assert_eq!(import(&a, "pkg/app.py", ".real").resolved.as_deref(), Some("pkg/real.py"));
    let os = import(&a, "pkg/app.py", "os");
    assert_eq!(os.resolved, None);
    assert_eq!(os.package, None);
}

#[test]
fn java_kotlin_and_cpp_fake_imports_in_block_comments_are_dropped() {
    let tmp = repo(&[
        (
            "java/com/acme/App.java",
            "package com.acme;\n/*\nimport com.acme.ghost.Fake;\n*/\n// import com.acme.ghost.LineFake;\nimport java.util.List;\nimport com.acme.real.Thing;\npublic class App {}\n",
        ),
        (
            "java/com/acme/real/Thing.java",
            "package com.acme.real;\npublic class Thing {}\n",
        ),
        (
            "java/com/acme/Ext.kt",
            "package com.acme\n/*\nimport com.acme.ghost.KFake\n*/\nimport java.util.List\n",
        ),
        ("cpp/include/real.hpp", "#pragma once\n"),
        (
            "cpp/src/app.cpp",
            "// #include \"fake/line.hpp\"\n/*\n#include \"real.hpp\"\n#include \"fake/block.hpp\"\n*/\n#include \"real.hpp\"\nint main() { return 0; }\n",
        ),
    ]);
    let a = analyze(&tmp);

    // Java: real imports only, all High
    let java_specs: Vec<(&str, ImportConfidence)> = file(&a, "java/com/acme/App.java")
        .imports
        .iter()
        .map(|i| (i.specifier.as_str(), i.confidence))
        .collect();
    assert_eq!(
        java_specs,
        vec![
            ("java.util.List", ImportConfidence::High),
            ("com.acme.real.Thing", ImportConfidence::High),
        ],
        "commented-out Java imports must be dropped: {java_specs:?}"
    );
    let thing = import(&a, "java/com/acme/App.java", "com.acme.real.Thing");
    assert_eq!(thing.kind, ImportKind::Internal);
    assert_eq!(thing.resolved.as_deref(), Some("java/com/acme/real/Thing.java"));
    assert_eq!(import(&a, "java/com/acme/App.java", "java.util.List").kind, ImportKind::Builtin);

    // Kotlin: the fake import inside /* */ is dropped
    let kt_specs: Vec<(&str, ImportConfidence)> = file(&a, "java/com/acme/Ext.kt")
        .imports
        .iter()
        .map(|i| (i.specifier.as_str(), i.confidence))
        .collect();
    assert_eq!(kt_specs, vec![("java.util.List", ImportConfidence::High)]);

    // C++: #include of real.hpp appears in a block comment and in code; only the
    // code one survives, and fake commented includes are dropped.
    let cpp = file(&a, "cpp/src/app.cpp");
    let cpp_specs: Vec<(&str, ImportConfidence)> =
        cpp.imports.iter().map(|i| (i.specifier.as_str(), i.confidence)).collect();
    assert_eq!(
        cpp_specs,
        vec![("real.hpp", ImportConfidence::High)],
        "commented #includes must be dropped and the real one kept once: {cpp_specs:?}"
    );
    let real_inc = import(&a, "cpp/src/app.cpp", "real.hpp");
    assert_eq!(real_inc.kind, ImportKind::Internal);
    assert_eq!(real_inc.resolved.as_deref(), Some("cpp/include/real.hpp"));
    assert!(
        !cpp.imports.iter().any(|i| i.specifier.contains("fake")),
        "fake C++ includes leaked: {:?}",
        cpp.imports.iter().map(|i| &i.specifier).collect::<Vec<_>>()
    );
}

#[test]
fn lexer_adapters_go_rust_csharp_keep_real_imports_high_and_drop_fakes() {
    let tmp = repo(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("sub/sub.go", "package sub\n\nconst X = 1\n"),
        (
            "main.go",
            "package main\n\nimport (\n\t\"fmt\"\n\t\"example.com/demo/sub\"\n)\n\n// import \"example.com/demo/fakecomment\"\n/*\nimport \"example.com/demo/fakeblock\"\n*/\nconst fakeRaw = `import \"example.com/demo/fakeraw\"`\nconst fakeStr = \"import \\\"example.com/demo/fakestr\\\"\"\n\nfunc main() {\n\t_ = fmt.Sprintf\n\t_ = sub.X\n}\n",
        ),
        (
            "rust/Cargo.toml",
            "[package]\nname = \"confidence_demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        (
            "rust/src/lib.rs",
            "pub mod real;\n\n// use ghost::Line;\n/*\nuse ghost::Block;\n/* nested use ghost::Nested; */\n*/\nconst S: &str = \"use ghost::Str;\";\nconst R: &str = r#\"use ghost::Raw;\"#;\n\nuse crate::real::Thing;\nuse serde::Serialize;\n",
        ),
        ("rust/src/real.rs", "pub struct Thing;\n"),
        (
            "csharp/App.cs",
            "using System;\n// using Ghost.Line;\n/*\nusing Ghost.Block;\n*/\nusing Acme.Real;\n\nnamespace Acme.App\n{\n    public class App\n    {\n        private const string S = \"using Ghost.String;\";\n        private const string V = @\"using Ghost.Verbatim;\";\n        private const string R = \"\"\"using Ghost.Raw;\"\"\";\n    }\n}\n",
        ),
        ("csharp/Real.cs", "namespace Acme.Real { public class Real {} }\n"),
    ]);
    let a = analyze(&tmp);
    assert_eq!(a.project_map.languages.get("Go"), Some(&2));
    assert_eq!(a.project_map.languages.get("Rust"), Some(&2));
    assert_eq!(a.project_map.languages.get("C#"), Some(&2));

    // Go
    let go: Vec<(&str, ImportConfidence)> = file(&a, "main.go")
        .imports
        .iter()
        .map(|i| (i.specifier.as_str(), i.confidence))
        .collect();
    assert_eq!(
        go,
        vec![("fmt", ImportConfidence::High), ("example.com/demo/sub", ImportConfidence::High)],
        "Go: only real code imports, all High: {go:?}"
    );
    assert_eq!(import(&a, "main.go", "example.com/demo/sub").resolved.as_deref(), Some("sub/sub.go"));
    assert_eq!(import(&a, "main.go", "fmt").kind, ImportKind::Builtin);

    // Rust
    let rust: Vec<(&str, ImportConfidence)> = file(&a, "rust/src/lib.rs")
        .imports
        .iter()
        .map(|i| (i.specifier.as_str(), i.confidence))
        .collect();
    assert_eq!(
        rust,
        vec![
            ("mod real", ImportConfidence::High),
            ("crate::real::Thing", ImportConfidence::High),
            ("serde::Serialize", ImportConfidence::High),
        ],
        "Rust: comments/strings/raw strings must not create imports: {rust:?}"
    );
    assert_eq!(import(&a, "rust/src/lib.rs", "mod real").resolved.as_deref(), Some("rust/src/real.rs"));
    assert_eq!(import(&a, "rust/src/lib.rs", "crate::real::Thing").kind, ImportKind::Internal);
    assert_eq!(import(&a, "rust/src/lib.rs", "serde::Serialize").kind, ImportKind::Package);

    // C#
    let cs: Vec<(&str, ImportConfidence)> = file(&a, "csharp/App.cs")
        .imports
        .iter()
        .map(|i| (i.specifier.as_str(), i.confidence))
        .collect();
    assert_eq!(
        cs,
        vec![("System", ImportConfidence::High), ("Acme.Real", ImportConfidence::High)],
        "C#: comment/string/verbatim/raw-string fakes must be dropped: {cs:?}"
    );
    assert_eq!(import(&a, "csharp/App.cs", "Acme.Real").resolved.as_deref(), Some("csharp/Real.cs"));
    assert_eq!(import(&a, "csharp/App.cs", "System").kind, ImportKind::Builtin);

    // Direct adapter calls agree on High for real imports from hand-written lexers.
    let go_direct = GoAdapter.analyze("x.go", "package x\nimport \"fmt\"\n");
    assert!(go_direct.imports.iter().all(|i| i.confidence == ImportConfidence::High));
    let rs_direct = RustAdapter.analyze("x.rs", "use std::fmt;\nmod util;\n");
    assert!(rs_direct.imports.iter().all(|i| i.confidence == ImportConfidence::High));
    let cs_direct = CsharpAdapter.analyze("X.cs", "using System;\n");
    assert!(cs_direct.imports.iter().all(|i| i.confidence == ImportConfidence::High));
    let py_direct = PythonAdapter.analyze("x.py", "from os import path\n");
    assert!(py_direct.imports.iter().all(|i| i.confidence == ImportConfidence::High));
    let java_direct = JvmAdapter.analyze("X.java", "import java.util.List;\n");
    assert!(java_direct.imports.iter().all(|i| i.confidence == ImportConfidence::High));
    let c_direct = CCppAdapter.analyze("x.c", "#include \"real.h\"\n");
    assert!(c_direct.imports.iter().all(|i| i.confidence == ImportConfidence::High));
}

// ---------------------------------------------------------------------------
// 3. Confidence-tiered unresolved-import gate
// ---------------------------------------------------------------------------

#[test]
fn medium_unresolved_is_advisory_by_default_and_does_not_block() {
    let tmp = repo(&[("src/app.ts", MEDIUM_TS)]);
    let a = analyze(&tmp);
    let imp = &file(&a, "src/app.ts").imports[0];
    assert_eq!(imp.specifier, "./missing-dynamic");
    assert_eq!(imp.kind, ImportKind::Unresolved);
    assert_eq!(imp.confidence, ImportConfidence::Medium);

    let r = assess(&tmp);
    assert_eq!(r.verdict, "PASS_WITH_ADVISORY", "default confidence policy must not block Medium unresolved");
    assert_eq!(r.blocking_count, 0);
    assert_eq!(r.advisory_count, 1);
    assert_eq!(r.findings.len(), 1, "only the advisory unresolvedImport finding: {:?}", r.findings);
    let f = &unresolved_findings(&r)[0];
    assert_eq!(f.rule_id, "unresolvedImport", "rule id must stay unresolvedImport");
    assert_eq!(f.dimension, "correctness");
    assert_eq!(f.severity, "medium", "severity must be downgraded from high");
    assert!(!f.blocking, "Medium unresolved must be advisory by default");
    assert_eq!(f.line, Some(1));
    assert_eq!(f.file.as_deref(), Some("src/app.ts"));
    let ev = f.evidence.as_deref().unwrap_or("");
    assert!(ev.contains("confidence=medium"), "evidence should carry confidence=medium: {ev:?}");
    assert!(ev.contains("imports ./missing-dynamic"), "evidence should keep the classic import detail: {ev:?}");
    // Raw metric still counts extracted unresolved imports (gating does not hide facts).
    assert_eq!(r.metrics.unresolved_imports, 1);

    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.blocking, 0);
    assert_eq!(row.advisory, 1);
    assert_eq!(row.status, "warn");
    assert_eq!(row.mode, "block", "legacy unresolvedImport config value is unchanged");
}

#[test]
fn comment_and_string_only_fake_imports_produce_no_dependency_no_metric_no_finding() {
    // Every fake below would have been an Unresolved import for the old regex
    // adapter (relative targets on their own lines inside a block comment, a
    // string or a template literal, plus require(...) text in comments/strings).
    let src = r#"
/*
import x from './ghost-static';
export { y } from './ghost-export';
import './ghost-side-effect';
require('./ghost-require');
*/
// require('./ghost-line');
const s = "require('./ghost-string')";
const t = `
import z from './ghost-template';
export * from './ghost-template-export';
require('./ghost-template-require');
`;
export const ok = 1;
"#;
    let tmp = repo(&[("src/app.ts", src)]);
    let a = analyze(&tmp);
    assert!(
        file(&a, "src/app.ts").imports.is_empty(),
        "fake imports must not produce dependencies: {:?}",
        file(&a, "src/app.ts").imports
    );
    let unresolved = a
        .project_map
        .files
        .iter()
        .flat_map(|f| &f.imports)
        .filter(|i| i.kind == ImportKind::Unresolved)
        .count();
    assert_eq!(unresolved, 0, "commented/quoted fakes must not be Unresolved imports");

    let r = assess(&tmp);
    assert_eq!(r.verdict, "PASS", "comment/string fakes must not block or warn: {:?}", r.findings);
    assert_eq!(r.blocking_count, 0);
    assert_eq!(r.advisory_count, 0);
    assert!(r.findings.is_empty(), "no findings expected, got {:?}", r.findings);
    assert_eq!(r.metrics.unresolved_imports, 0);
    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.status, "pass");
    assert_eq!(row.advisory, 0);

    // CLI agrees: clean exit 0 and compact counters show zero unresolved imports.
    let out = atlas(tmp.path(), &["audit", ".", "--json"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["verdict"], "PASS");
    assert_eq!(v["blocking"], 0);
    assert_eq!(v["advisory"], 0);
    assert_eq!(v["unresolvedImports"], 0);
}

#[test]
fn high_unresolved_in_code_still_blocks_by_default_with_legacy_evidence() {
    let tmp = repo(&[("src/app.ts", HIGH_TS)]);
    let a = analyze(&tmp);
    let imp = &file(&a, "src/app.ts").imports[0];
    assert_eq!(imp.kind, ImportKind::Unresolved);
    assert_eq!(imp.confidence, ImportConfidence::High, "static import in code must be High");

    let r = assess(&tmp);
    assert_eq!(r.verdict, "BLOCKED");
    assert_eq!(r.blocking_count, 1);
    assert_eq!(r.advisory_count, 0);
    assert_eq!(r.findings.len(), 1);
    let f = &unresolved_findings(&r)[0];
    assert!(f.blocking, "High unresolved still blocks by default");
    assert_eq!(f.severity, "high", "High findings keep the legacy severity");
    assert_eq!(f.title, "Unresolved import");
    assert_eq!(
        f.evidence.as_deref(),
        Some("src/app.ts:1 imports ./missing-static"),
        "High finding evidence must remain byte-identical to pre-confidence output"
    );
    assert_eq!(r.metrics.unresolved_imports, 1);
    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.mode, "block");
    assert_eq!(row.status, "fail");
    assert_eq!(row.blocking, 1);
    assert_eq!(row.advisory, 0);
}

#[test]
fn confidence_policy_warn_matches_default_advisory_behaviour() {
    let tmp = repo_with_config(&[("src/app.ts", MEDIUM_TS)], CONF_WARN_YAML);
    let r = assess(&tmp);
    assert_eq!(r.verdict, "PASS_WITH_ADVISORY");
    assert_eq!(r.blocking_count, 0);
    assert_eq!(r.advisory_count, 1);
    let f = &unresolved_findings(&r)[0];
    assert!(!f.blocking);
    assert_eq!(f.severity, "medium");
    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.status, "warn");
    assert_eq!(row.blocking, 0);
}

#[test]
fn confidence_policy_block_makes_medium_unresolved_block() {
    let tmp = repo_with_config(&[("src/app.ts", MEDIUM_TS)], CONF_BLOCK_YAML);
    let cfg = load_config(tmp.path()).unwrap();
    assert_eq!(cfg.gates.unresolved_import_confidence, "block");
    let a = analyze(&tmp);
    let r = assess_repo(tmp.path(), &a, &cfg, None, Some("2026-01-01T00:00:00Z".into())).unwrap();
    assert_eq!(r.verdict, "BLOCKED");
    assert_eq!(r.blocking_count, 1);
    assert_eq!(r.advisory_count, 0);
    let f = &unresolved_findings(&r)[0];
    assert!(f.blocking, "block policy must make Medium unresolved blocking");
    assert_eq!(f.rule_id, "unresolvedImport");
    assert_eq!(f.severity, "medium");
    assert!(f.evidence.as_deref().unwrap_or("").contains("confidence=medium"));
    assert_eq!(r.metrics.unresolved_imports, 1);
    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.mode, "block");
    assert_eq!(row.status, "fail");
    assert_eq!(row.blocking, 1);
    assert_eq!(row.advisory, 0);
}

#[test]
fn confidence_policy_off_suppresses_medium_findings() {
    let tmp = repo_with_config(&[("src/app.ts", MEDIUM_TS)], CONF_OFF_YAML);
    let cfg = load_config(tmp.path()).unwrap();
    assert_eq!(cfg.gates.unresolved_import_confidence, "off");
    let a = analyze(&tmp);
    // The import is still extracted; only the finding is suppressed.
    assert_eq!(file(&a, "src/app.ts").imports.len(), 1);
    assert_eq!(file(&a, "src/app.ts").imports[0].kind, ImportKind::Unresolved);

    let r = assess_repo(tmp.path(), &a, &cfg, None, Some("2026-01-01T00:00:00Z".into())).unwrap();
    assert_eq!(r.verdict, "PASS", "off emits no finding for Medium unresolved: {:?}", r.findings);
    assert_eq!(r.blocking_count, 0);
    assert_eq!(r.advisory_count, 0);
    assert!(r.findings.is_empty(), "no findings expected, got {:?}", r.findings);
    assert_eq!(r.metrics.unresolved_imports, 1, "raw metric still reflects the extracted unresolved import");
    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.status, "pass");
    assert_eq!(row.blocking, 0);
    assert_eq!(row.advisory, 0);
}

#[test]
fn high_unresolved_stays_blocking_under_every_confidence_policy() {
    for yaml in [CONF_WARN_YAML, CONF_BLOCK_YAML, CONF_OFF_YAML] {
        let tmp = repo_with_config(&[("src/app.ts", HIGH_TS)], yaml);
        let r = assess(&tmp);
        assert_eq!(r.verdict, "BLOCKED", "High unresolved must still block with policy: {yaml:?}");
        assert_eq!(r.blocking_count, 1, "policy: {yaml:?}");
        let f = &unresolved_findings(&r)[0];
        assert!(f.blocking, "High unresolved blocking with policy: {yaml:?}");
        assert_eq!(f.severity, "high");
        assert_eq!(f.evidence.as_deref(), Some("src/app.ts:1 imports ./missing-static"));
    }
}

#[test]
fn unresolved_import_off_is_the_master_switch_even_for_confidence_block() {
    let yaml = "schemaVersion: \"0.2\"\ngates:\n  unresolvedImport: off\n  unresolvedImportConfidence: block\n";
    let tmp = repo_with_config(&[("src/app.ts", MEDIUM_TS)], yaml);
    let r = assess(&tmp);
    assert_eq!(r.verdict, "PASS", "unresolvedImport: off must silence Medium even when confidence policy is block");
    assert_eq!(r.blocking_count, 0);
    assert_eq!(r.advisory_count, 0);
    assert!(r.findings.is_empty(), "findings: {:?}", r.findings);
    assert_eq!(r.metrics.unresolved_imports, 1);
    let row = gate_row(&r, "unresolvedImport");
    assert_eq!(row.mode, "off");
    assert_eq!(row.status, "off");
    assert_eq!(row.blocking, 0);
    assert_eq!(row.advisory, 0);
}

#[test]
fn low_confidence_unresolved_is_tiered_like_medium() {
    // Default policy: Low -> advisory with severity low and confidence=low evidence.
    let tmp = repo(&[("src/app.ts", MEDIUM_TS)]);
    let mut a = analyze(&tmp);
    for f in &mut a.project_map.files {
        for i in &mut f.imports {
            i.confidence = ImportConfidence::Low;
        }
    }
    let cfg = load_config(tmp.path()).unwrap();
    let r = assess_repo(tmp.path(), &a, &cfg, None, Some("2026-01-01T00:00:00Z".into())).unwrap();
    assert_eq!(r.verdict, "PASS_WITH_ADVISORY");
    assert_eq!(r.blocking_count, 0);
    assert_eq!(r.advisory_count, 1);
    let f = &unresolved_findings(&r)[0];
    assert!(!f.blocking);
    assert_eq!(f.severity, "low");
    assert!(f.evidence.as_deref().unwrap_or("").contains("confidence=low"));

    // Block policy: Low -> blocking too.
    let tmp2 = repo_with_config(&[("src/app.ts", MEDIUM_TS)], CONF_BLOCK_YAML);
    let mut a2 = analyze(&tmp2);
    for f in &mut a2.project_map.files {
        for i in &mut f.imports {
            i.confidence = ImportConfidence::Low;
        }
    }
    let cfg2 = load_config(tmp2.path()).unwrap();
    let r2 = assess_repo(tmp2.path(), &a2, &cfg2, None, Some("2026-01-01T00:00:00Z".into())).unwrap();
    assert_eq!(r2.verdict, "BLOCKED");
    assert_eq!(r2.blocking_count, 1);
    let f2 = &unresolved_findings(&r2)[0];
    assert!(f2.blocking);
    assert_eq!(f2.severity, "low");
}

// ---------------------------------------------------------------------------
// 4. CLI contract (`atlas audit` / `atlas gate`)
// ---------------------------------------------------------------------------

#[test]
fn cli_audit_and_gate_follow_confidence_tiers_without_changing_exit_codes() {
    // Medium + default warn: PASS_WITH_ADVISORY, exit 0 for audit and gate.
    let tmp = repo(&[("src/app.ts", MEDIUM_TS)]);
    let out = atlas(tmp.path(), &["audit", ".", "--json"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("audit --json must be JSON");
    assert_eq!(v["verdict"], "PASS_WITH_ADVISORY");
    assert_eq!(v["blocking"], 0);
    assert_eq!(v["advisory"], 1);
    assert_eq!(v["unresolvedImports"], 1);
    assert_eq!(v["cycles"], 0);
    assert_eq!(v["boundaryViolations"], 0);
    assert_eq!(v["languages"], 1);

    let out = atlas(tmp.path(), &["audit", "."]);
    assert_eq!(out.status.code(), Some(0), "advisory-only audit must exit 0");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("Verdict: PASS_WITH_ADVISORY"), "{text}");
    assert!(
        text.contains("blocking: 0  advisory: 1  cycles: 0  boundary: 0  unresolved: 1  languages: 1"),
        "audit counters (unresolved metric is still the raw extracted count):\n{text}"
    );
    let gate = atlas(tmp.path(), &["gate", ".", "--quiet"]);
    assert_eq!(gate.status.code(), Some(0), "medium advisory must not fail the gate: {}", String::from_utf8_lossy(&gate.stderr));

    // Medium + block policy: BLOCKED, exit 1 for audit and gate.
    let tmp = repo_with_config(&[("src/app.ts", MEDIUM_TS)], CONF_BLOCK_YAML);
    let out = atlas(tmp.path(), &["audit", ".", "--json"]);
    assert_eq!(out.status.code(), Some(1), "BLOCKED audit must exit 1");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["verdict"], "BLOCKED");
    assert_eq!(v["blocking"], 1);
    assert_eq!(v["advisory"], 0);
    let gate = atlas(tmp.path(), &["gate", ".", "--quiet"]);
    assert_eq!(gate.status.code(), Some(1), "confidence block policy must fail the gate");

    // High code-region unresolved: BLOCKED by default even though policy defaults to warn.
    let tmp = repo(&[("src/app.ts", HIGH_TS)]);
    let out = atlas(tmp.path(), &["audit", ".", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["verdict"], "BLOCKED");
    assert_eq!(v["blocking"], 1);
    assert_eq!(v["advisory"], 0);
    let gate = atlas(tmp.path(), &["gate", ".", "--quiet"]);
    assert_eq!(gate.status.code(), Some(1));
}
