//! Integration tests for TypeScript `tsconfig.json` / `jsconfig.json`
//! `compilerOptions.baseUrl` + `paths` alias resolution.
//!
//! Every test builds a throwaway repository, runs the real `analyze_repo`
//! pipeline and inspects the resulting `ImportRef`s, dependency-graph edges and
//! (where relevant) boundary findings from `assess_repo`.

use std::fs;
use std::path::Path;

use autoatlas::analyze::analyze_repo;
use autoatlas::assess::assess_repo;
use autoatlas::config::{BoundaryRule, Config};
use autoatlas::model::{AnalysisResult, ImportKind, ImportRef, SourceFile};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, text).unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
}

fn analyze(root: &Path) -> AnalysisResult {
    analyze_repo(root, &Config::default(), Some("2026-01-01T00:00:00Z".into()))
        .unwrap_or_else(|e| panic!("analyze_repo failed: {e:#}"))
}

fn file<'a>(a: &'a AnalysisResult, path: &str) -> &'a SourceFile {
    a.project_map
        .files
        .iter()
        .find(|f| f.path == path)
        .unwrap_or_else(|| {
            panic!(
                "missing analyzed file {path}; got {:?}",
                a.project_map.files.iter().map(|f| &f.path).collect::<Vec<_>>()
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
                "missing import {spec:?} in {from}; got {:?}",
                f.imports.iter().map(|i| &i.specifier).collect::<Vec<_>>()
            )
        })
}

#[track_caller]
fn assert_internal(a: &AnalysisResult, from: &str, spec: &str, expected_resolved: &str) {
    let i = import(a, from, spec);
    assert_eq!(i.kind, ImportKind::Internal, "{from} -> {spec}: {i:?}");
    assert_eq!(i.resolved.as_deref(), Some(expected_resolved), "{from} -> {spec}");
    assert_eq!(i.package, None, "{from} -> {spec} must not keep a package name");
}

#[track_caller]
fn assert_package(a: &AnalysisResult, from: &str, spec: &str, expected_package: &str) {
    let i = import(a, from, spec);
    assert_eq!(i.kind, ImportKind::Package, "{from} -> {spec}: {i:?}");
    assert_eq!(i.resolved, None);
    assert_eq!(i.package.as_deref(), Some(expected_package), "{from} -> {spec}");
}

#[track_caller]
fn assert_unresolved(a: &AnalysisResult, from: &str, spec: &str) {
    let i = import(a, from, spec);
    assert_eq!(i.kind, ImportKind::Unresolved, "{from} -> {spec}: {i:?}");
    assert_eq!(i.resolved, None);
    assert_eq!(i.package, None, "a matched alias must not fall back to a package");
}

// ---------------------------------------------------------------------------
// (a) paths + baseUrl wildcards, multiple candidates, index/extension
//     resolution, dependency-graph edges and a boundary finding
// ---------------------------------------------------------------------------

#[test]
fn paths_wildcard_resolves_internal_files_edges_and_boundary() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": {
      "@/*": ["src/*"],
      "@shared/*": ["shared/*"],
      "@fallback/*": ["src/generated/*", "shared/fallback/*"],
      "@ui": ["src/components/ui/index.tsx"]
    }
  }
}"#,
    );
    write(
        root,
        "src/app.ts",
        r#"import { invoice } from "@/billing/invoice";
import { Button } from "@/components/ui";
import { thing } from "@fallback/thing";
import { money } from "@shared/utils/format";
import { legacy } from "@/legacy.js";
import { legacy as rawLegacy } from "@/legacy?raw";
import { ui } from "@ui";
import React from "react";
export const app = [invoice, Button, thing, money, legacy, rawLegacy, ui, React];
"#,
    );
    write(root, "src/billing/invoice.ts", "export const invoice = 1;\n");
    write(root, "src/components/ui/index.tsx", "export const Button = () => null;\n");
    write(root, "shared/fallback/thing.ts", "export const thing = 1;\n");
    write(root, "shared/utils/format.ts", "export const money = (n: number) => n;\n");
    write(root, "src/legacy.ts", "export const legacy = 1;\n");

    let a = analyze(root);

    // wildcard pattern -> repo-relative file, extension omitted
    assert_internal(&a, "src/app.ts", "@/billing/invoice", "src/billing/invoice.ts");
    // directory import resolves to index.tsx
    assert_internal(&a, "src/app.ts", "@/components/ui", "src/components/ui/index.tsx");
    // the first substitution has no file, the second candidate does
    assert_internal(&a, "src/app.ts", "@fallback/thing", "shared/fallback/thing.ts");
    assert_internal(&a, "src/app.ts", "@shared/utils/format", "shared/utils/format.ts");
    // alias + explicit .js specifier maps to the .ts source, like relative imports
    assert_internal(&a, "src/app.ts", "@/legacy.js", "src/legacy.ts");
    // the pre-existing query-string stripping also applies to aliases
    assert_internal(&a, "src/app.ts", "@/legacy?raw", "src/legacy.ts");
    // exact (wildcard-free) pattern
    assert_internal(&a, "src/app.ts", "@ui", "src/components/ui/index.tsx");
    // unmatched bare import keeps the original Package classification
    assert_package(&a, "src/app.ts", "react", "react");

    // The dependency graph records the alias import as a real internal edge.
    let has_edge = |from: &str, to: &str| {
        a.graph
            .edges
            .iter()
            .any(|e| e.from == from && e.to == to && e.edge_type == "imports")
    };
    let edge_list: Vec<(&str, &str)> = a.graph.edges.iter().map(|e| (e.from.as_str(), e.to.as_str())).collect();
    assert!(has_edge("mod:src", "mod:src/billing"), "alias edge missing; edges: {edge_list:?}");
    assert!(has_edge("mod:src", "mod:src/components/ui"), "alias edge missing; edges: {edge_list:?}");
    assert!(has_edge("mod:src", "mod:shared/utils"), "alias edge missing; edges: {edge_list:?}");
    assert!(has_edge("mod:src", "mod:shared/fallback"), "alias edge missing; edges: {edge_list:?}");

    // A boundary rule on the resolved target fires for the alias-importing file.
    let mut cfg = Config::default();
    cfg.architecture.boundaries.push(BoundaryRule {
        id: "app-cannot-import-billing".into(),
        from: "src/app.ts".into(),
        deny: vec!["src/billing/**".into()],
        message: Some("billing is a separate layer".into()),
    });
    let assessment = assess_repo(root, &a, &cfg, None, Some("2026-01-01T00:00:00Z".into())).unwrap();
    let violation = assessment
        .findings
        .iter()
        .find(|f| f.rule_id == "boundary")
        .unwrap_or_else(|| {
            panic!(
                "no boundary finding for the resolved alias import; findings: {:?}",
                assessment.findings.iter().map(|f| (&f.rule_id, &f.message)).collect::<Vec<_>>()
            )
        });
    assert_eq!(violation.file.as_deref(), Some("src/app.ts"));
    assert!(violation.message.contains("src/billing/invoice.ts"), "{}", violation.message);
    assert!(violation.message.contains("app-cannot-import-billing"), "{}", violation.message);
}

// ---------------------------------------------------------------------------
// (b) baseUrl bare imports + (c) the nearest nested tsconfig shadows the root
// ---------------------------------------------------------------------------

#[test]
fn base_url_bare_imports_and_nested_tsconfig_nearest_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": "src",
    "paths": { "@/*": ["*"] }
  }
}"#,
    );
    write(
        root,
        "src/app.ts",
        r#"import { invoice } from "billing/invoice";
import { invoice as viaPath } from "@/billing/invoice";
import { fmt } from "shared/format";
import { cart as rootCart } from "@/cart";
"#,
    );
    write(root, "src/billing/invoice.ts", "export const invoice = 1;\n");
    write(root, "src/shared/format.ts", "export const fmt = () => 'root';\n");
    write(root, "src/cart.ts", "export const cart = 'ROOT DECOY';\n");

    // Nested project: its own tsconfig must shadow the root one.
    write(
        root,
        "apps/web/tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": { "@/*": ["features/*"], "@web/*": ["features/*"] }
  }
}"#,
    );
    write(
        root,
        "apps/web/features/home.ts",
        r#"import { cart } from "@/cart";
import { cart as viaWeb } from "@web/cart";
import { fmt } from "shared/format";
import { invoice } from "billing/invoice";
"#,
    );
    write(root, "apps/web/features/cart.ts", "export const cart = 'NESTED';\n");
    write(root, "apps/web/shared/format.ts", "export const fmt = () => 'web';\n");
    write(root, "apps/web/billing/invoice.ts", "export const invoice = 'web';\n");

    let a = analyze(root);

    // root baseUrl "src" + bare import -> src/billing/invoice.ts
    assert_internal(&a, "src/app.ts", "billing/invoice", "src/billing/invoice.ts");
    // root paths "@/*" anchored at baseUrl ("src") -> src/billing/invoice.ts
    assert_internal(&a, "src/app.ts", "@/billing/invoice", "src/billing/invoice.ts");
    assert_internal(&a, "src/app.ts", "shared/format", "src/shared/format.ts");
    assert_internal(&a, "src/app.ts", "@/cart", "src/cart.ts");

    // nested tsconfig wins: "@/cart" maps to apps/web/features/cart.ts, not root src/cart.ts
    assert_internal(&a, "apps/web/features/home.ts", "@/cart", "apps/web/features/cart.ts");
    assert_internal(&a, "apps/web/features/home.ts", "@web/cart", "apps/web/features/cart.ts");
    // nested baseUrl "." -> apps/web/shared/format.ts (not root src/shared/format.ts)
    assert_internal(&a, "apps/web/features/home.ts", "shared/format", "apps/web/shared/format.ts");
    // nested baseUrl "." -> apps/web/billing/invoice.ts (not root src/billing/invoice.ts)
    assert_internal(&a, "apps/web/features/home.ts", "billing/invoice", "apps/web/billing/invoice.ts");
}

// ---------------------------------------------------------------------------
// (d) pattern matched but no target exists -> Unresolved, never Package
// ---------------------------------------------------------------------------

#[test]
fn missing_alias_target_is_unresolved_not_package() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": {
      "@/*": ["src/*"],
      "@exact": ["src/exact.ts"]
    }
  }
}"#,
    );
    write(
        root,
        "src/app.ts",
        r#"import { gone } from "@/does/not/exist";
import { gone2 } from "@/missing";
import { gone3 } from "@exact";
import { gone4 } from "@/chained.js";
import { pkg } from "@scope/elsewhere";
import { pad } from "left-pad";
"#,
    );
    write(root, "src/other/index.ts", "export const other = 1;\n");
    // Decoys that must not satisfy any of the missing imports above.
    write(root, "src/exact.ts.bak", "not a module\n");
    write(root, "src/missing.js.map", "{}\n");

    let a = analyze(root);
    assert_unresolved(&a, "src/app.ts", "@/does/not/exist");
    assert_unresolved(&a, "src/app.ts", "@/missing");
    assert_unresolved(&a, "src/app.ts", "@exact");
    assert_unresolved(&a, "src/app.ts", "@/chained.js");
    // Patterns that do not match leave the legacy package classification intact.
    assert_package(&a, "src/app.ts", "@scope/elsewhere", "@scope/elsewhere");
    assert_package(&a, "src/app.ts", "left-pad", "left-pad");
}

// ---------------------------------------------------------------------------
// (e) JSONC: line/block comments and trailing commas (strings stay intact)
// ---------------------------------------------------------------------------

#[test]
fn jsonc_comments_and_trailing_commas_are_tolerated() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tsconfig.json",
        r#"{
  // line comment before compilerOptions
  "compilerOptions": {
    /* block comment with "quotes", braces } and commas , */
    "baseUrl": "src", // trailing line comment
    "paths": {
      "@/*": [ "lib/*", ], // trailing comma in the candidate array
      "@docs/*": ["../docs/*"], /* entry with a trailing comma after it */
    },
    "outDir": "https://example.com/out//dist", // "//" inside a string must survive
    "strict": true,
  },
}"#,
    );
    write(
        root,
        "src/app.ts",
        r#"import { x } from "@/x";
import { readme } from "@docs/readme";
"#,
    );
    write(root, "src/lib/x.ts", "export const x = 1;\n");
    write(root, "docs/readme.json", "{}\n");

    let a = analyze(root);
    assert_internal(&a, "src/app.ts", "@/x", "src/lib/x.ts");
    // "../docs/*" is anchored at baseUrl "src" and normalizes to docs/readme.json
    assert_internal(&a, "src/app.ts", "@docs/readme", "docs/readme.json");
}

// ---------------------------------------------------------------------------
// jsconfig.json fallback and tsconfig.json precedence in the same directory
// ---------------------------------------------------------------------------

#[test]
fn jsconfig_is_used_and_tsconfig_takes_precedence_in_same_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "jsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": { "~/*": ["js-lib/*"] }
  }
}"#,
    );
    write(root, "web/main.js", "import { add } from '~/math';\n");
    write(root, "js-lib/math.js", "export const add = (a, b) => a + b;\n");
    write(root, "ts-lib/math.ts", "export const add = (a: number, b: number) => a + b;\n");

    let a = analyze(root);
    assert_internal(&a, "web/main.js", "~/math", "js-lib/math.js");

    // Adding a tsconfig.json in the same directory makes it the nearer choice.
    write(
        root,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": ".",
    "paths": { "~/*": ["ts-lib/*"] }
  }
}"#,
    );
    let a = analyze(root);
    assert_internal(&a, "web/main.js", "~/math", "ts-lib/math.ts");
}

// ---------------------------------------------------------------------------
// (g) relative imports and the pre-existing classifications do not regress
// ---------------------------------------------------------------------------

#[test]
fn relative_imports_and_existing_classifications_are_unchanged() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "baseUrl": "src",
    "paths": { "@/*": ["*"] }
  }
}"#,
    );
    write(
        root,
        "src/app.ts",
        r#"import { a } from "./sibling";
import { b } from "./sibling.js";
import { c } from "./folder";
import { d } from "./plain.json";
import { e } from "fs";
import * as path from "node:path";
import lodash from "lodash/fp";
import { scoped } from "@scope/pkg/subpath";
import { alias } from "@/sibling";
import { gone } from "./missing";
import { goneAlias } from "@/missing";
"#,
    );
    write(root, "src/sibling.ts", "export const a = 1; export const b = 2; export const alias = 3;\n");
    write(root, "src/folder/index.ts", "export const c = 3;\n");
    write(root, "src/plain.json", "{\"d\": 4}\n");

    let a = analyze(root);
    assert_internal(&a, "src/app.ts", "./sibling", "src/sibling.ts");
    assert_internal(&a, "src/app.ts", "./sibling.js", "src/sibling.ts");
    assert_internal(&a, "src/app.ts", "./folder", "src/folder/index.ts");
    assert_internal(&a, "src/app.ts", "./plain.json", "src/plain.json");
    assert_internal(&a, "src/app.ts", "@/sibling", "src/sibling.ts");

    assert_eq!(import(&a, "src/app.ts", "fs").kind, ImportKind::Builtin);
    assert_eq!(import(&a, "src/app.ts", "node:path").kind, ImportKind::Builtin);
    assert_package(&a, "src/app.ts", "lodash/fp", "lodash");
    assert_package(&a, "src/app.ts", "@scope/pkg/subpath", "@scope/pkg");
    assert_unresolved(&a, "src/app.ts", "./missing");
    assert_unresolved(&a, "src/app.ts", "@/missing");
}

// ---------------------------------------------------------------------------
// paths without baseUrl anchor at the config directory; exact patterns and the
// longest prefix win; multi-`*` patterns are ignored (documented limitation)
// ---------------------------------------------------------------------------

#[test]
fn paths_without_base_url_anchor_at_config_dir_and_specificity_applies() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tsconfig.json",
        r#"{
  "compilerOptions": {
    "paths": {
      "@*": ["src/generic/*"],
      "@app/*": ["src/specific/*"],
      "@ui": ["src/specific/ui.tsx"],
      "two/*/stars/*": ["src/nope/*"]
    }
  }
}"#,
    );
    write(
        root,
        "src/main.ts",
        r#"import { s } from "@app/x";
import { g } from "@other/x";
import { ui } from "@ui";
import { t } from "two/a/stars/b";
"#,
    );
    // A file in a nested directory still resolves paths from the config dir.
    write(root, "src/nested/deep.ts", "import { g } from \"@other/x\";\nexport const deep = g;\n");

    write(root, "src/specific/x.ts", "export const s = 1;\n");
    write(root, "src/generic/app/x.ts", "export const wrong = 'generic decoy';\n");
    write(root, "src/generic/other/x.ts", "export const g = 1;\n");
    write(root, "src/specific/ui.tsx", "export const ui = () => null;\n");
    write(root, "src/generic/ui.ts", "export const wrongUi = 'generic decoy';\n");

    let a = analyze(root);
    // longest prefix "@app/*" beats "@*" (the generic decoy is not chosen)
    assert_internal(&a, "src/main.ts", "@app/x", "src/specific/x.ts");
    assert_internal(&a, "src/main.ts", "@other/x", "src/generic/other/x.ts");
    // exact pattern "@ui" beats the "@*" wildcard
    assert_internal(&a, "src/main.ts", "@ui", "src/specific/ui.tsx");
    // paths without baseUrl are anchored at the tsconfig directory, not the importer's
    assert_internal(&a, "src/nested/deep.ts", "@other/x", "src/generic/other/x.ts");
    // multi-`*` pattern is skipped -> unmatched -> legacy Package classification
    assert_package(&a, "src/main.ts", "two/a/stars/b", "two");
}
