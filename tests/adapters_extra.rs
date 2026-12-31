//! End-to-end tests for the Go, Rust and C# language adapters.
//!
//! Each test copies a small fixture repository, runs the real `analyze_repo`
//! pipeline and checks internal / builtin / package classification plus cycle
//! detection through the real assessment pipeline.

use std::fs;
use std::path::{Path, PathBuf};

use autoatlas::adapters::csharp::CsharpAdapter;
use autoatlas::adapters::go::GoAdapter;
use autoatlas::adapters::registry;
use autoatlas::adapters::rustlang::RustAdapter;
use autoatlas::adapters::LanguageAdapter;
use autoatlas::analyze::analyze_repo;
use autoatlas::assess::assess_repo;
use autoatlas::config::load_config;
use autoatlas::model::{AnalysisResult, ImportKind, ImportRef, SourceFile};

fn fixture_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("adapter-fixtures")
        .join(name)
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
}

/// Copy a fixture into a fresh temp repo and analyze it. The TempDir is
/// returned so the repo stays alive for the whole test.
fn analyze_fixture(name: &str) -> (tempfile::TempDir, AnalysisResult) {
    let tmp = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir(name), tmp.path());
    let cfg = load_config(tmp.path()).unwrap();
    let a = analyze_repo(tmp.path(), &cfg, Some("2026-01-01T00:00:00Z".into())).unwrap();
    (tmp, a)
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
    let f = file(a, from);
    f.imports
        .iter()
        .find(|i| i.specifier == spec)
        .unwrap_or_else(|| {
            panic!(
                "{from}: missing import {spec:?}; got {:?}",
                f.imports
                    .iter()
                    .map(|i| (&i.specifier, i.kind.clone(), &i.resolved, &i.package))
                    .collect::<Vec<_>>()
            )
        })
}

fn assert_internal(a: &AnalysisResult, from: &str, spec: &str, target: &str) {
    let imp = import(a, from, spec);
    assert_eq!(
        imp.kind,
        ImportKind::Internal,
        "{from} -> {spec} should be Internal"
    );
    assert_eq!(
        imp.resolved.as_deref(),
        Some(target),
        "{from} -> {spec} should resolve to {target}"
    );
    assert!(imp.package.is_none());
}

fn assert_builtin(a: &AnalysisResult, from: &str, spec: &str) {
    let imp = import(a, from, spec);
    assert_eq!(
        imp.kind,
        ImportKind::Builtin,
        "{from} -> {spec} should be Builtin"
    );
    assert_eq!(imp.resolved, None);
    assert_eq!(imp.package, None);
}

fn assert_package(a: &AnalysisResult, from: &str, spec: &str, package: &str) {
    let imp = import(a, from, spec);
    assert_eq!(
        imp.kind,
        ImportKind::Package,
        "{from} -> {spec} should be Package"
    );
    assert_eq!(imp.resolved, None);
    assert_eq!(
        imp.package.as_deref(),
        Some(package),
        "{from} -> {spec} package name"
    );
}

fn assert_no_unresolved(a: &AnalysisResult) {
    let mut unresolved = Vec::new();
    for f in &a.project_map.files {
        for i in &f.imports {
            if i.kind == ImportKind::Unresolved {
                unresolved.push(format!("{}:{}", f.path, i.specifier));
            }
        }
    }
    assert!(
        unresolved.is_empty(),
        "unexpected unresolved imports: {unresolved:?}"
    );
}

fn has_edge(a: &AnalysisResult, from: &str, to: &str) -> bool {
    a.graph
        .edges
        .iter()
        .any(|e| e.from == from && e.to == to && e.edge_type == "imports")
}

fn assert_one_cycle(a: &AnalysisResult, tmp: &tempfile::TempDir) {
    let cfg = load_config(tmp.path()).unwrap();
    let r = assess_repo(
        tmp.path(),
        a,
        &cfg,
        None,
        Some("2026-01-01T00:00:01Z".into()),
    )
    .unwrap();
    let cycles = r.findings.iter().filter(|f| f.rule_id == "cycles").count();
    assert!(cycles >= 1, "expected at least one cycle finding, got {cycles}");
    assert!(r.findings.iter().any(|f| f.rule_id == "cycles" && f.blocking));
}

// ---------------------------------------------------------------------------
// Go
// ---------------------------------------------------------------------------

#[test]
fn go_resolves_module_imports_and_classifies_stdlib_packages_cycles() {
    let (tmp, a) = analyze_fixture("go");
    let pm = &a.project_map;

    assert_eq!(pm.languages.get("Go"), Some(&4));
    assert_eq!(pm.stats.source_files, 4);
    assert_eq!(pm.language_coverage.len(), 1);
    let cov = &pm.language_coverage[0];
    assert_eq!(cov.adapter, "go");
    assert_eq!(cov.language, "Go");
    assert!(cov.capabilities.imports);
    assert!(!cov.capabilities.exports);
    assert!(!cov.capabilities.complexity);
    assert!(!cov.capabilities.package_graph);

    // go.mod: module example.com/demo. The leading "Go " in the raw import
    // specifiers is only the display; specifiers themselves are plain paths.
    let invoice = file(&a, "billing/invoice.go");
    let specs: Vec<&str> = invoice.imports.iter().map(|i| i.specifier.as_str()).collect();
    assert_eq!(
        specs,
        vec![
            "fmt",
            "net/http",
            "example.com/demo/orders",       // alias "alias"
            "example.com/demo/auth",         // dot import
            "github.com/lib/pq",             // blank import
            "example.com/demo/internal/money",
        ],
        "grouped import block, aliases, dot and blank imports must all be extracted in source order"
    );
    assert!(invoice.imports.iter().all(|i| i.language == "go"));
    assert!(
        invoice.imports.iter().all(|i| !i.specifier.contains("fake")),
        "imports inside comments and string literals must be ignored"
    );

    // aliased / dot / plain module imports -> first deterministic package file
    assert_internal(&a, "billing/invoice.go", "example.com/demo/orders", "orders/order.go");
    assert_internal(&a, "billing/invoice.go", "example.com/demo/auth", "auth/session.go");
    assert_internal(
        &a,
        "billing/invoice.go",
        "example.com/demo/internal/money",
        "internal/money/money.go",
    );
    // stdlib -> Builtin; third-party module path -> Package
    assert_builtin(&a, "billing/invoice.go", "fmt");
    assert_builtin(&a, "billing/invoice.go", "net/http");
    assert_package(
        &a,
        "billing/invoice.go",
        "github.com/lib/pq",
        "github.com/lib/pq",
    );

    // second package: one non-aliased module import and one stdlib import
    assert_internal(&a, "orders/order.go", "example.com/demo/billing", "billing/invoice.go");
    assert_builtin(&a, "orders/order.go", "strings");
    assert_builtin(&a, "internal/money/money.go", "errors");

    assert_no_unresolved(&a);

    // billing <-> orders is a two-module cycle observed as bidirectional edges.
    assert!(has_edge(&a, "mod:billing", "mod:orders"));
    assert!(has_edge(&a, "mod:orders", "mod:billing"));
    assert_one_cycle(&a, &tmp);
}

// ---------------------------------------------------------------------------
// Rust
// ---------------------------------------------------------------------------

#[test]
fn rust_resolves_crate_self_super_and_mod_files_and_classifies_crates() {
    let (tmp, a) = analyze_fixture("rust");
    let pm = &a.project_map;

    assert_eq!(pm.languages.get("Rust"), Some(&9));
    assert_eq!(pm.stats.source_files, 9);
    assert_eq!(pm.language_coverage.len(), 1);
    let cov = &pm.language_coverage[0];
    assert_eq!(cov.adapter, "rust");
    assert_eq!(cov.language, "Rust");
    assert!(cov.capabilities.imports);
    assert!(!cov.capabilities.exports);
    assert!(!cov.capabilities.complexity);
    assert!(!cov.capabilities.package_graph);

    // `mod foo;` in src/lib.rs -> src/foo/mod.rs or src/foo.rs
    assert_internal(&a, "src/lib.rs", "mod auth", "src/auth/mod.rs");
    assert_internal(&a, "src/lib.rs", "mod billing", "src/billing/mod.rs");
    assert_internal(&a, "src/lib.rs", "mod orders", "src/orders/mod.rs");
    assert_internal(&a, "src/lib.rs", "mod util", "src/util.rs");

    // use crate::... (single, grouped, with trailing item names)
    assert_internal(&a, "src/lib.rs", "crate::billing::invoice::Invoice", "src/billing/invoice.rs");
    assert_internal(&a, "src/lib.rs", "crate::auth::session::Session", "src/auth/session.rs");
    assert_internal(&a, "src/lib.rs", "crate::util::Cents", "src/util.rs");

    // grouped `use serde::{Deserialize, Serialize};` is flattened into two leaves
    assert_package(&a, "src/lib.rs", "serde::Serialize", "serde");
    assert_package(&a, "src/lib.rs", "serde::Deserialize", "serde");
    assert_builtin(&a, "src/lib.rs", "std::collections::HashMap");

    // inline modules and literals/comments are not imports
    let lib_specs: Vec<&str> = file(&a, "src/lib.rs").imports.iter().map(|i| i.specifier.as_str()).collect();
    assert!(!lib_specs.iter().any(|s| s.contains("inline_helpers")), "inline mod must not be an import: {lib_specs:?}");
    assert!(lib_specs.iter().all(|s| !s.contains("fake") && !s.contains("commented")), "fake imports leaked: {lib_specs:?}");

    // self::, super:: and mod inside nested modules
    assert_internal(&a, "src/billing/mod.rs", "mod invoice", "src/billing/invoice.rs");
    assert_internal(&a, "src/billing/mod.rs", "self::invoice::Invoice", "src/billing/invoice.rs");
    assert_internal(&a, "src/billing/mod.rs", "crate::auth::session::Session", "src/auth/session.rs");
    assert_internal(&a, "src/billing/mod.rs", "crate::orders::Order", "src/orders/mod.rs");

    assert_internal(&a, "src/billing/invoice.rs", "super::super::util::Cents", "src/util.rs");
    assert_internal(&a, "src/billing/invoice.rs", "crate::orders::order::Order", "src/orders/order.rs");

    assert_internal(&a, "src/orders/mod.rs", "mod order", "src/orders/order.rs");
    assert_internal(&a, "src/orders/mod.rs", "self::order::Order", "src/orders/order.rs");
    assert_internal(&a, "src/orders/mod.rs", "crate::billing::invoice::Invoice", "src/billing/invoice.rs");
    assert_internal(&a, "src/orders/mod.rs", "crate::util::*", "src/util.rs");

    assert_internal(&a, "src/orders/order.rs", "super::*", "src/orders/mod.rs");
    assert_internal(&a, "src/orders/order.rs", "crate::billing::Invoice", "src/billing/mod.rs");

    assert_internal(&a, "src/auth/mod.rs", "mod session", "src/auth/session.rs");
    assert_internal(&a, "src/auth/mod.rs", "self::session::Session", "src/auth/session.rs");
    assert_internal(&a, "src/auth/session.rs", "mod token", "src/auth/session/token.rs");
    assert_internal(&a, "src/auth/session.rs", "self::token::Token", "src/auth/session/token.rs");

    // builtin sysroot crates vs external crates
    assert_builtin(&a, "src/auth/session.rs", "alloc::string::String");
    assert_builtin(&a, "src/auth/session/token.rs", "std::sync::Arc");
    assert_builtin(&a, "src/orders/mod.rs", "alloc::vec::Vec");
    assert_builtin(&a, "src/util.rs", "core::fmt");
    assert_builtin(&a, "src/billing/invoice.rs", "std::fmt");
    assert_builtin(&a, "src/billing/mod.rs", "std::fmt");
    assert_package(&a, "src/billing/mod.rs", "serde::Serialize", "serde");
    assert_package(&a, "src/billing/invoice.rs", "chrono::Utc", "chrono");
    assert_package(&a, "src/orders/order.rs", "serde_json::Value", "serde_json");

    assert_no_unresolved(&a);

    // src/billing <-> src/orders cycle (via crate::orders::Order / crate::billing::Invoice)
    assert!(has_edge(&a, "mod:src/billing", "mod:src/orders"));
    assert!(has_edge(&a, "mod:src/orders", "mod:src/billing"));
    assert_one_cycle(&a, &tmp);
}

// ---------------------------------------------------------------------------
// C#
// ---------------------------------------------------------------------------

#[test]
fn csharp_resolves_using_namespaces_and_classifies_system_packages_cycles() {
    let (tmp, a) = analyze_fixture("csharp");
    let pm = &a.project_map;

    assert_eq!(pm.languages.get("C#"), Some(&5));
    assert_eq!(pm.stats.source_files, 5);
    assert_eq!(pm.language_coverage.len(), 1);
    let cov = &pm.language_coverage[0];
    assert_eq!(cov.adapter, "csharp");
    assert_eq!(cov.language, "C#");
    assert!(cov.capabilities.imports);
    assert!(!cov.capabilities.exports);
    assert!(!cov.capabilities.complexity);
    assert!(!cov.capabilities.package_graph);

    let invoice = file(&a, "Billing/Invoice.cs");
    let specs: Vec<&str> = invoice.imports.iter().map(|i| i.specifier.as_str()).collect();
    assert_eq!(
        specs,
        vec![
            "System",
            "System.Collections.Generic",
            "Acme.Orders",                // plain using
            "Acme.Auth.Session",          // using static
            "Acme.Utils",                 // namespace -> namespace-named file
            "Newtonsoft.Json",            // external package namespace
            "Acme.Orders.Order",          // alias target
            "Acme.Auth",                  // global:: prefixed
        ],
        "using directives (incl. static/alias/global::) in source order; using statements/declarations and fake text must be skipped"
    );
    assert!(invoice.imports.iter().all(|i| i.language == "csharp"));
    assert!(invoice.imports.iter().all(|i| !i.specifier.contains("fake") && i.specifier != "var" && !i.specifier.starts_with("System.IO")));

    assert_internal(&a, "Billing/Invoice.cs", "Acme.Orders", "Orders/Order.cs");
    assert_internal(&a, "Billing/Invoice.cs", "Acme.Auth.Session", "Auth/Session.cs");
    assert_internal(&a, "Billing/Invoice.cs", "Acme.Utils", "Utils/Cents.cs");
    assert_internal(&a, "Billing/Invoice.cs", "Acme.Orders.Order", "Orders/Order.cs");
    assert_internal(&a, "Billing/Invoice.cs", "Acme.Auth", "Auth/Session.cs");
    assert_builtin(&a, "Billing/Invoice.cs", "System");
    assert_builtin(&a, "Billing/Invoice.cs", "System.Collections.Generic");
    assert_package(&a, "Billing/Invoice.cs", "Newtonsoft.Json", "Newtonsoft.Json");

    // global using + global using static + file-scoped namespace + multi-namespace file
    let order = file(&a, "Orders/Order.cs");
    let order_specs: Vec<&str> = order.imports.iter().map(|i| i.specifier.as_str()).collect();
    assert_eq!(
        order_specs,
        vec![
            "System.Linq",
            "System.Math",
            "Acme.Billing",
            "Acme.Shared.Tags",
            "Acme.Shared.Money",
        ]
    );
    assert_internal(&a, "Orders/Order.cs", "Acme.Billing", "Billing/Invoice.cs");
    assert_internal(&a, "Orders/Order.cs", "Acme.Shared.Tags", "Shared/Common.cs");
    assert_internal(&a, "Orders/Order.cs", "Acme.Shared.Money", "Shared/Common.cs");
    assert_builtin(&a, "Orders/Order.cs", "System.Linq");
    assert_builtin(&a, "Orders/Order.cs", "System.Math");

    // usings after a file-scoped namespace declaration are still directives
    assert_builtin(&a, "Auth/Session.cs", "System.Diagnostics");
    assert_builtin(&a, "Auth/Session.cs", "System.String");

    assert_no_unresolved(&a);

    // Acme.Billing <-> Acme.Orders cycle through using directives
    assert!(has_edge(&a, "mod:Billing", "mod:Orders"));
    assert!(has_edge(&a, "mod:Orders", "mod:Billing"));
    assert_one_cycle(&a, &tmp);
}

#[test]
fn csharp_analyze_collects_nested_and_multiple_namespaces() {
    let parsed = CsharpAdapter.analyze(
        "Demo.cs",
        "namespace A { namespace B { class C {} } }\nnamespace D.E;\nclass F {}\n",
    );
    // Outer `namespace A` is recorded as well as the full nested `A.B`, then the
    // top-level file-scoped `D.E`; all declared namespaces are kept in order.
    assert_eq!(parsed.package_decl.as_deref(), Some("A\nA.B\nD.E"));
    assert!(parsed.imports.is_empty());

    // fake usings in comments / normal / verbatim / raw strings are ignored
    let parsed = CsharpAdapter.analyze(
        "Fake.cs",
        "// using Nope.Comment;\n/* using Nope.Block; */\nclass X { string a = \"using Nope.Normal;\"; string b = @\"using Nope.Verbose;\"; string c = \"\"\"using Nope.Raw;\"\"\"; }\n",
    );
    assert!(parsed.imports.is_empty(), "fake imports leaked: {:?}", parsed.imports.iter().map(|i| &i.specifier).collect::<Vec<_>>());
    assert_eq!(parsed.package_decl, None);
}

#[test]
fn go_analyze_handles_single_line_alias_dot_blank_and_ignores_quoted_imports() {
    let src = concat!(
        "package demo\n",
        "import alias \"example.com/a\"\n",
        "import . \"example.com/b\"\n",
        "import _ \"example.com/c\"\n",
        "import \"fmt\"\n",
        "import /* inline comment */ raw \"example.com/d\"\n",
        "const s = \"import \\\"example.com/fake\\\"\"\n",
        "// import \"example.com/also-fake\"\n",
        "const r = `import \"example.com/raw-fake\"`\n",
    );
    let parsed = GoAdapter.analyze("demo.go", src);
    let specs: Vec<&str> = parsed.imports.iter().map(|i| i.specifier.as_str()).collect();
    assert_eq!(
        specs,
        vec![
            "example.com/a",
            "example.com/b",
            "example.com/c",
            "fmt",
            "example.com/d",
        ],
        "single-line imports, comments between tokens and aliases"
    );
    let lines: Vec<usize> = parsed.imports.iter().map(|i| i.line).collect();
    assert_eq!(lines, vec![2, 3, 4, 5, 6]);
    assert!(parsed.package_decl.is_none());
    assert!(parsed.exports.is_empty());
}

#[test]
fn rust_analyze_flattens_groups_globs_aliases_and_skips_inline_mods() {
    let src = concat!(
        "use serde::{Serialize, Deserialize as De};\n",
        "use crate::foo::{self, bar::{Baz, *}};\n",
        "use std::io::*;\n",
        "pub mod keep;\n",
        "mod inline { fn x() {} }\n",
        "const S: &str = \"use fake::X;\";\n",
        "const R: &str = r#\"use fake::Y;\"#;\n",
        "const C: char = 'u';\n",
        "/* use fake::Z; */\n",
    );
    let parsed = RustAdapter.analyze("x.rs", src);
    let specs: Vec<&str> = parsed.imports.iter().map(|i| i.specifier.as_str()).collect();
    assert_eq!(
        specs,
        vec![
            "serde::Serialize",
            "serde::Deserialize",
            "crate::foo::self",
            "crate::foo::bar::Baz",
            "crate::foo::bar::*",
            "std::io::*",
            "mod keep",
        ],
        "grouped / nested / glob / aliased use trees are flattened to leaf paths; only external mod declarations are imports"
    );
    assert!(!specs.iter().any(|s| s.contains("fake") || s.contains("inline")));
}

// ---------------------------------------------------------------------------
// Registry / capabilities
// ---------------------------------------------------------------------------

#[test]
fn registry_registers_go_rust_and_csharp_with_imports_only_capabilities() {
    let adapters = registry();
    for (id, display, ext) in [("go", "Go", "go"), ("rust", "Rust", "rs"), ("csharp", "C#", "cs")] {
        let a = adapters
            .iter()
            .find(|a| a.id() == id)
            .unwrap_or_else(|| panic!("adapter {id} not registered"));
        assert_eq!(a.display_name(), display);
        assert!(a.extensions().contains(&ext), "{id} should claim .{ext}");
        let c = a.capabilities();
        assert!(c.imports, "{id} imports capability");
        assert!(!c.exports, "{id} exports capability must be false");
        assert!(!c.complexity, "{id} complexity capability must be false");
        assert!(!c.package_graph, "{id} package_graph capability must be false");
    }
    // the pre-existing adapters stay registered
    for id in ["typescript", "python", "jvm", "clike"] {
        assert!(adapters.iter().any(|a| a.id() == id), "existing adapter {id} missing");
    }
    assert_eq!(adapters.len(), 7);
}
