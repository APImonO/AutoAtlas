use anyhow::{Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::Path;
use std::process::Command;
use walkdir::WalkDir;

use crate::adapters::{adapter_for, registry, ParsedFile, ProjectView};
use crate::config::{Config, AUTODIR};
use crate::model::*;
use crate::util::*;

const SKIP_DIRS: &[&str] = &[
    ".git", "node_modules", "target", "dist", "build", "coverage", ".autoatlas", ".next",
    ".nuxt", ".turbo", ".cache", "__pycache__", ".venv", "venv", ".idea", "vendor",
];

fn build_exclude_set(extra: &[String]) -> GlobSet {
    let mut b = GlobSetBuilder::new();
    for p in extra {
        if let Ok(g) = Glob::new(p) {
            b.add(g);
        }
        if let Some(stripped) = p.strip_suffix("/**") {
            if let Ok(g) = Glob::new(&format!("{}/", stripped)) {
                b.add(g);
            }
        }
    }
    b.build().unwrap_or_else(|_| GlobSetBuilder::new().build().unwrap())
}

fn walk_files(root: &Path, extra_excludes: &[String]) -> Result<BTreeSet<String>> {
    let excludes = build_exclude_set(extra_excludes);
    let skip: HashSet<&str> = SKIP_DIRS.iter().copied().collect();
    let mut out = BTreeSet::new();
    for entry in WalkDir::new(root).into_iter().filter_entry(|e| {
        if e.depth() == 0 {
            return true;
        }
        if e.file_type().is_dir() {
            let name = e.file_name().to_string_lossy();
            return !skip.contains(name.as_ref());
        }
        true
    }) {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if rel.is_empty() || excludes.is_match(&rel) {
            continue;
        }
        out.insert(rel);
    }
    Ok(out)
}

fn git_commit(root: &Path) -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .current_dir(root)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn repo_name(root: &Path) -> String {
    if let Some(v) = read_json(&root.join("package.json")) {
        if let Some(name) = v.get("name").and_then(|n| n.as_str()) {
            if !name.is_empty() {
                return name.to_string();
            }
        }
    }
    root.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "repo".into())
}

pub fn analyze_repo(root: &Path, config: &Config, generated_at: Option<String>) -> Result<AnalysisResult> {
    let generated_at = generated_at.unwrap_or_else(now_iso);
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let all_files = walk_files(&root, &config.exclude)?;
    let adapters = registry();

    let mut sources: BTreeMap<String, ParsedFile> = BTreeMap::new();
    // path -> (language display, loc, is_test, module)
    let mut meta: BTreeMap<String, (String, usize, bool, String)> = BTreeMap::new();

    for rel in &all_files {
        let adapter = match adapter_for(&adapters, rel) {
            Some(a) => a,
            None => continue,
        };
        let text = match fs::read_to_string(root.join(rel)) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let parsed = adapter.analyze(rel, &text);
        let loc = if text.is_empty() { 0 } else { text.lines().count() };
        meta.insert(rel.clone(), (adapter.display_name().to_string(), loc, is_test_path(rel), module_for(rel)));
        sources.insert(rel.clone(), parsed);
    }

    let view = ProjectView { root: &root, all_files: &all_files, sources: &sources };
    let mut files: Vec<SourceFile> = Vec::new();
    for (path, parsed) in &sources {
        let adapter = match adapter_for(&adapters, path) {
            Some(a) => a,
            None => continue,
        };
        let (language, loc, is_test, module) = meta.get(path).cloned().unwrap_or_default();
        let mut imports: Vec<ImportRef> = Vec::new();
        for raw in &parsed.imports {
            let r = adapter.resolve(path, raw, &view);
            imports.push(ImportRef {
                specifier: raw.specifier.clone(),
                line: raw.line,
                kind: r.kind,
                resolved: r.resolved,
                package: r.package,
                language: adapter.id().to_string(),
                confidence: raw.confidence,
            });
        }
        files.push(SourceFile {
            path: path.clone(),
            language,
            loc,
            module,
            is_test,
            imports,
            exports: parsed.exports.clone(),
        });
    }

    let mut stats = Stats::default();
    stats.files_scanned = all_files.len();
    stats.source_files = files.len();
    stats.test_files = files.iter().filter(|f| f.is_test).count();
    stats.loc = files.iter().map(|f| f.loc).sum();

    let mut languages: BTreeMap<String, usize> = BTreeMap::new();
    for f in &files {
        *languages.entry(f.language.clone()).or_insert(0) += 1;
    }

    // modules
    let mut mod_map: BTreeMap<String, ModuleInfo> = BTreeMap::new();
    for f in &files {
        let e = mod_map.entry(f.module.clone()).or_insert_with(|| ModuleInfo {
            id: module_id(&f.module),
            path: f.module.clone(),
            name: module_name(&f.module),
            files: vec![],
            loc: 0,
            fan_in: 0,
            fan_out: 0,
        });
        e.files.push(f.path.clone());
        e.loc += f.loc;
    }

    // aggregate module -> module edges, internal imports only
    let file_module: BTreeMap<&str, &str> = files.iter().map(|f| (f.path.as_str(), f.module.as_str())).collect();
    let mut edge_acc: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    for f in &files {
        for imp in &f.imports {
            if imp.kind != ImportKind::Internal {
                continue;
            }
            let target = match &imp.resolved {
                Some(t) => t,
                None => continue,
            };
            let to_mod = match file_module.get(target.as_str()) {
                Some(m) => *m,
                None => continue,
            };
            if to_mod == f.module {
                continue;
            }
            let key = (f.module.clone(), to_mod.to_string());
            let e = edge_acc.entry(key).or_insert((0, format!("{}:{}", f.path, imp.line)));
            e.0 += 1;
        }
    }
    let mut edges: Vec<GraphEdge> = edge_acc
        .into_iter()
        .map(|((from, to), (count, evidence))| GraphEdge {
            from: module_id(&from),
            to: module_id(&to),
            edge_type: "imports".to_string(),
            count,
            evidence,
            confidence: "observed".to_string(),
        })
        .collect();
    edges.sort_by(|a, b| (a.from.as_str(), a.to.as_str()).cmp(&(b.from.as_str(), b.to.as_str())));

    for e in &edges {
        if let Some(m) = mod_map.get_mut(e.from.trim_start_matches("mod:")) {
            m.fan_out += e.count;
        }
        if let Some(m) = mod_map.get_mut(e.to.trim_start_matches("mod:")) {
            m.fan_in += e.count;
        }
    }

    let modules: Vec<ModuleInfo> = mod_map.into_values().collect();
    stats.modules = modules.len();

    let nodes: Vec<GraphNode> = modules
        .iter()
        .map(|m| GraphNode {
            id: m.id.clone(),
            node_type: "module".into(),
            name: m.name.clone(),
            layer: "code".into(),
            meta: Some(serde_json::json!({"path": m.path, "files": m.files.len(), "loc": m.loc})),
        })
        .collect();

    // language coverage
    let mut coverage: Vec<LanguageCoverage> = Vec::new();
    for a in &adapters {
        let count = files.iter().filter(|f| f.language == a.display_name()).count();
        if count == 0 {
            continue;
        }
        let caps = a.capabilities();
        let mut applied = vec!["cycles".to_string(), "boundary".to_string(), "largeFile".to_string(), "secret".to_string(), "moduleWithoutTests".to_string()];
        if caps.imports {
            applied.push("unresolvedImport".to_string());
        }
        coverage.push(LanguageCoverage {
            language: a.display_name().to_string(),
            adapter: a.id().to_string(),
            files: count,
            capabilities: caps,
            checks_applied: applied,
            checks_not_applied: vec![
                "complexity".into(),
                "exports/symbols".into(),
                "packageGraph".into(),
                "build/typecheck/tests/coverage/mutation".into(),
                "SAST/SCA/license/packageExistence".into(),
            ],
        });
    }

    let notes = vec![
        "Module = directory containing each source file (v0.2 heuristic).".to_string(),
        "Language adapters use lightweight static import extraction in v0.2.0; tree-sitter/LSP upgrade is planned.".to_string(),
        "tsconfig path aliases are not resolved in v0.2.0.".to_string(),
        "Runtime-observed dependencies and service/config topology are not captured in v0.2.0.".to_string(),
        "Complexity, exports, package graph, tests, coverage, SAST/SCA/license scans are not measured in v0.2.0.".to_string(),
    ];

    let pm = ProjectMap {
        schema_version: "0.2".into(),
        generated_at: generated_at.clone(),
        repo_name: repo_name(&root),
        commit: git_commit(&root),
        stats,
        languages,
        modules,
        files,
        language_coverage: coverage,
        notes,
    };

    let mut cov = BTreeMap::new();
    cov.insert("code".to_string(), true);
    cov.insert("package".to_string(), false);
    cov.insert("service".to_string(), false);
    cov.insert("config".to_string(), false);

    let graph = DependencyGraph {
        schema_version: "0.2".into(),
        generated_at,
        nodes,
        edges,
        coverage: cov,
        coverage_gaps: vec![
            "package / service / runtime-config dependency layers are not extracted in v0.2.0".into(),
            "runtime traces are not collected; edges are static observations only".into(),
        ],
    };

    Ok(AnalysisResult { root: root.to_string_lossy().replace('\\', "/"), project_map: pm, graph })
}

pub fn render_report(result: &AnalysisResult) -> String {
    let pm = &result.project_map;
    let mut s = String::new();
    s.push_str(&format!("# AutoAtlas Analyze Report — {}\n\n", pm.repo_name));
    s.push_str(&format!("- generated: {}\n- commit: {}\n- schemaVersion: {}\n\n", pm.generated_at, pm.commit.clone().unwrap_or_else(|| "n/a".into()), pm.schema_version));
    s.push_str("## Snapshot\n\n| Metric | Value |\n|---|---|\n");
    s.push_str(&format!("| Files scanned | {} |\n| Source files | {} |\n| Test files | {} |\n| Modules | {} |\n| Source LOC | {} |\n\n", pm.stats.files_scanned, pm.stats.source_files, pm.stats.test_files, pm.stats.modules, pm.stats.loc));
    s.push_str("## Languages\n\n| Language | Files |\n|---|---:|\n");
    for (lang, n) in &pm.languages { s.push_str(&format!("| {} | {} |\n", lang, n)); }
    s.push_str("\n## Modules (by LOC)\n\n| Module | Path | Files | LOC | Fan-in | Fan-out |\n|---|---|---:|---:|---:|---:|\n");
    let mut mods: Vec<&ModuleInfo> = pm.modules.iter().collect();
    mods.sort_by(|a, b| b.loc.cmp(&a.loc).then(a.path.cmp(&b.path)));
    for m in mods.iter().take(30) {
        s.push_str(&format!("| {} | `{}` | {} | {} | {} | {} |\n", m.name, m.path, m.files.len(), m.loc, m.fan_in, m.fan_out));
    }
    s.push_str("\n## Language coverage\n\n| Language | Adapter | Files | Imports | Complexity | Package graph |\n|---|---|---:|---|---|---|\n");
    for c in &pm.language_coverage {
        s.push_str(&format!("| {} | {} | {} | {} | {} | {} |\n", c.language, c.adapter, c.files, c.capabilities.imports, c.capabilities.complexity, c.capabilities.package_graph));
    }
    s.push_str("\n## Notes\n\n");
    for n in &pm.notes { s.push_str(&format!("- {}\n", n)); }
    for g in &result.graph.coverage_gaps { s.push_str(&format!("- gap: {}\n", g)); }
    s.push_str("\n## Next\n\n- `atlas assess .` — quality findings and Quality Passport\n- `atlas prompt --goal \"...\" --module <module>` — generate a task card + prompt\n- `atlas gate .` — CI-style verdict with exit code\n");
    s
}

pub fn write_artifacts(result: &AnalysisResult) -> Result<()> {
    let root = std::path::PathBuf::from(&result.root);
    let dir = root.join(AUTODIR);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("project.map.json"), serde_json::to_string_pretty(&result.project_map)? + "\n")?;
    fs::write(dir.join("dependency.graph.json"), serde_json::to_string_pretty(&result.graph)? + "\n")?;
    fs::write(dir.join("report.md"), render_report(result))?;
    Ok(())
}

pub fn analyze_and_write(root: &Path, config: &Config) -> Result<AnalysisResult> {
    let r = analyze_repo(root, config, None).with_context(|| format!("analyze {}", root.display()))?;
    write_artifacts(&r)?;
    Ok(r)
}
