import fs from "node:fs";
import path from "node:path";
import type {
  AnalysisResult,
  DependencyGraph,
  FileInfo,
  GraphEdge,
  GraphNode,
  ModuleInfo,
  PackageDecl,
  ProjectMap,
} from "../types.js";
import { AUTODIR, loadConfig, type AtlasConfig } from "./config.js";
import {
  getCommit,
  isEntryName,
  isSourceFile,
  isTestPath,
  languageFor,
  moduleDisplayName,
  moduleIdForPath,
  readJsonIfExists,
  walkFiles,
  writeFileEnsured,
  countLines,
  todayIso,
} from "./util.js";
import { loadTsconfigInfo, parseSourceText, resolveSpecifier, type ResolveContext } from "./tsgraph.js";

interface PackageJsonLike {
  name?: string;
  dependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
}

const PACKAGE_SECTIONS = [
  "dependencies",
  "devDependencies",
  "peerDependencies",
  "optionalDependencies",
] as const;

export function collectPackages(pkg: PackageJsonLike | null): PackageDecl[] {
  if (!pkg) return [];
  const out: PackageDecl[] = [];
  for (const section of PACKAGE_SECTIONS) {
    const deps = pkg[section];
    if (!deps) continue;
    for (const [name, range] of Object.entries(deps)) {
      out.push({ name, range: String(range), section });
    }
  }
  return out.sort((a, b) => a.name.localeCompare(b.name));
}

export interface AnalyzeOptions {
  config?: AtlasConfig;
  generatedAt?: string;
}

export function analyzeRepo(root: string, options: AnalyzeOptions = {}): AnalysisResult {
  const absRoot = path.resolve(root);
  const config = options.config ?? loadConfig(absRoot).config;
  const generatedAt = options.generatedAt ?? todayIso();

  const walk = walkFiles(absRoot, config.exclude);
  const filesSet = new Set(walk.files);
  const pkg = readJsonIfExists<PackageJsonLike>(path.join(absRoot, "package.json"));
  const packages = collectPackages(pkg);
  const tsconfig = loadTsconfigInfo(absRoot);

  const ctx: ResolveContext = { root: absRoot, filesSet, aliases: tsconfig.aliases };
  const files: FileInfo[] = [];
  const languages: Record<string, number> = {};
  let sourceLoc = 0;

  for (const rel of walk.files) {
    if (!isSourceFile(rel)) continue;
    const abs = path.join(absRoot, rel);
    let text: string;
    try {
      text = fs.readFileSync(abs, "utf8");
    } catch {
      continue;
    }
    const parsed = parseSourceText(rel, text);
    const imports = parsed.imports.map((raw) => {
      const resolved = resolveSpecifier(rel, raw.specifier, ctx);
      return {
        specifier: raw.specifier,
        line: raw.line,
        kind: resolved.kind,
        resolved: resolved.resolved,
        ...(resolved.packageName ? { packageName: resolved.packageName } : {}),
        ...(raw.typeOnly ? { typeOnly: true } : {}),
      };
    });
    const loc = countLines(text);
    sourceLoc += loc;
    const lang = languageFor(rel);
    languages[lang] = (languages[lang] ?? 0) + 1;
    files.push({
      path: rel,
      language: lang,
      loc,
      bytes: Buffer.byteLength(text, "utf8"),
      moduleId: moduleIdForPath(rel),
      isTest: isTestPath(rel),
      isEntry: isEntryName(rel),
      imports,
      exports: parsed.exports,
      functions: parsed.functions,
    });
  }

  const fileByPath = new Map(files.map((f) => [f.path, f]));
  const moduleMap = new Map<string, ModuleInfo>();
  for (const file of files) {
    const modulePath = file.moduleId.slice("mod:".length);
    let m = moduleMap.get(file.moduleId);
    if (!m) {
      m = {
        id: file.moduleId,
        path: modulePath,
        name: moduleDisplayName(modulePath),
        files: [],
        loc: 0,
        fanIn: 0,
        fanOut: 0,
      };
      moduleMap.set(file.moduleId, m);
    }
    m.files.push(file.path);
    m.loc += file.loc;
  }

  type EdgeAcc = { from: string; to: string; type: GraphEdge["type"]; count: number; evidence: string };
  const edgeMap = new Map<string, EdgeAcc>();
  const packageImportedBy = new Map<string, Set<string>>();
  const packageRanges = new Map(packages.map((p) => [p.name, p.range]));

  const addEdge = (from: string, to: string, type: GraphEdge["type"], evidence: string) => {
    const key = `${from}\u0000${to}`;
    const existing = edgeMap.get(key);
    if (existing) {
      existing.count += 1;
    } else {
      edgeMap.set(key, { from, to, type, count: 1, evidence });
    }
  };

  for (const file of files) {
    for (const imp of file.imports) {
      if (imp.kind === "internal" && imp.resolved) {
        const target = fileByPath.get(imp.resolved);
        if (!target) continue;
        if (target.moduleId === file.moduleId) continue;
        addEdge(file.moduleId, target.moduleId, "imports", `${file.path}:${imp.line}`);
      } else if (imp.kind === "package" && imp.packageName) {
        addEdge(file.moduleId, `pkg:${imp.packageName}`, "depends_on", `${file.path}:${imp.line}`);
        if (!packageImportedBy.has(imp.packageName)) packageImportedBy.set(imp.packageName, new Set());
        packageImportedBy.get(imp.packageName)!.add(file.moduleId);
      }
    }
  }

  const nodes: GraphNode[] = [];
  for (const m of moduleMap.values()) nodes.push({
    id: m.id,
    type: "module",
    name: m.name,
    layer: "code",
    meta: { path: m.path, files: m.files.length, loc: m.loc },
  });
  for (const pkgName of [...packageImportedBy.keys()].sort()) {
    nodes.push({
      id: `pkg:${pkgName}`,
      type: "package",
      name: pkgName,
      layer: "package",
      meta: {
        version: packageRanges.get(pkgName) ?? null,
        importedByModules: packageImportedBy.get(pkgName)?.size ?? 0,
      },
    });
  }

  const edges: GraphEdge[] = [...edgeMap.values()]
    .map((e) => ({ ...e, confidence: "observed" as const }))
    .sort((a, b) => (a.from === b.from ? a.to.localeCompare(b.to) : a.from.localeCompare(b.from)));

  // fan-in / fan-out over module -> module edges
  for (const m of moduleMap.values()) {
    m.fanIn = edges.filter((e) => e.to === m.id && e.type === "imports").reduce((n, e) => n + e.count, 0);
    m.fanOut = edges.filter((e) => e.from === m.id && e.type === "imports").reduce((n, e) => n + e.count, 0);
  }

  const unresolvedInternal = files.flatMap((f) => f.imports).filter((i) => i.kind === "unresolved").length;

  const modules = [...moduleMap.values()].sort((a, b) => a.path.localeCompare(b.path));
  const projectMap: ProjectMap = {
    schemaVersion: "0.1",
    generatedAt,
    repoName: pkg?.name ?? path.basename(absRoot),
    commit: getCommit(absRoot),
    stats: {
      filesScanned: walk.files.length,
      sourceFiles: files.length,
      testFiles: files.filter((f) => f.isTest).length,
      loc: sourceLoc,
      sourceLoc,
      modules: modules.length,
    },
    languages,
    modules,
    files,
    packages,
    resolution: {
      tsconfigPathAliases: tsconfig.aliases.length > 0,
      unresolvedInternalImports: unresolvedInternal,
      notes: [
        "Module = containing directory of each source file (v0.1 heuristic).",
        tsconfig.aliases.length > 0
          ? `Resolved ${tsconfig.aliases.length} tsconfig path alias pattern(s).`
          : "No tsconfig path aliases were loaded.",
        "Imports are collected from static import/export declarations plus literal dynamic import() and require().",
        "Runtime-observed dependencies and service topology are not captured in v0.1.",
      ],
    },
  };

  const graph: DependencyGraph = {
    schemaVersion: "0.1",
    generatedAt,
    nodes,
    edges,
    coverage: {
      code: true,
      package: true,
      service: false,
      config: false,
      gaps: [
        "service / runtime dependency layer not extracted in v0.1",
        "runtime traces not collected; edges are static observations only",
      ],
    },
  };

  return { root: absRoot, projectMap, graph };
}

export function renderAnalyzeReport(result: AnalysisResult): string {
  const { projectMap: pm, graph } = result;
  const lines: string[] = [];
  lines.push(`# AutoAtlas Analyze Report — ${pm.repoName}`, "");
  lines.push(`- generated: ${pm.generatedAt}`);
  lines.push(`- commit: ${pm.commit ?? "n/a"}`);
  lines.push(`- schemaVersion: ${pm.schemaVersion}`, "");

  lines.push("## Snapshot", "");
  lines.push("| Metric | Value |", "|---|---|");
  lines.push(`| Files scanned | ${pm.stats.filesScanned} |`);
  lines.push(`| Source files | ${pm.stats.sourceFiles} |`);
  lines.push(`| Test files | ${pm.stats.testFiles} |`);
  lines.push(`| Modules | ${pm.stats.modules} |`);
  lines.push(`| Source LOC | ${pm.stats.sourceLoc} |`, "");

  lines.push("## Languages", "");
  for (const [lang, n] of Object.entries(pm.languages).sort((a, b) => b[1] - a[1])) lines.push(`- ${lang}: ${n} files`);
  lines.push("");

  lines.push("## Modules (by LOC)", "");
  lines.push("| Module | Path | Files | LOC | Fan-in | Fan-out |", "|---|---|---:|---:|---:|---:|");
  for (const m of [...pm.modules].sort((a, b) => b.loc - a.loc).slice(0, 25)) {
    lines.push(`| ${m.name} | \`${m.path}\` | ${m.files.length} | ${m.loc} | ${m.fanIn} | ${m.fanOut} |`);
  }
  if (pm.modules.length > 25) lines.push("", `_… ${pm.modules.length - 25} more modules in project.map.json_`);
  lines.push("");

  const hotspots = [...pm.modules].sort((a, b) => b.fanIn - a.fanIn).filter((m) => m.fanIn > 0).slice(0, 8);
  if (hotspots.length > 0) {
    lines.push("## Hotspots (highest fan-in)", "");
    for (const m of hotspots) lines.push(`- **${m.name}** — ${m.fanIn} inflows from other modules`);
    lines.push("");
  }

  const packageNodes = graph.nodes.filter((n) => n.type === "package");
  if (packageNodes.length > 0) {
    lines.push("## Imported packages", "");
    lines.push("| Package | Declared version | Imported by modules |", "|---|---|---|");
    for (const n of packageNodes) {
      const meta = n.meta as { version?: string | null; importedByModules?: number } | undefined;
      lines.push(`| ${n.name} | ${meta?.version ?? "—"} | ${meta?.importedByModules ?? "—"} |`);
    }
    lines.push("");
  }

  lines.push("## Resolution & coverage", "");
  lines.push(`- tsconfig path aliases loaded: ${pm.resolution.tsconfigPathAliases ? "yes" : "no"}`);
  lines.push(`- unresolved internal imports: ${pm.resolution.unresolvedInternalImports}`);
  lines.push(`- graph edges: ${graph.edges.length}; nodes: ${graph.nodes.length}`);
  for (const note of pm.resolution.notes) lines.push(`- ${note}`);
  for (const gap of graph.coverage.gaps) lines.push(`- gap: ${gap}`);
  lines.push("");

  lines.push("## Next", "");
  lines.push("- `atlas assess .` — quality findings and Quality Passport");
  lines.push("- `atlas prompt --goal \"...\" --module <module-name>` — generate a task card + prompt");
  lines.push("- `atlas gate .` — CI-style verdict with exit code");
  lines.push("");
  return lines.join("\n");
}

export interface WrittenArtifacts {
  dir: string;
  mapPath: string;
  graphPath: string;
  reportPath: string;
}

export function writeAnalysisArtifacts(result: AnalysisResult): WrittenArtifacts {
  const dir = path.join(result.root, AUTODIR);
  const mapPath = path.join(dir, "project.map.json");
  const graphPath = path.join(dir, "dependency.graph.json");
  const reportPath = path.join(dir, "report.md");
  writeFileEnsured(mapPath, JSON.stringify(result.projectMap, null, 2) + "\n");
  writeFileEnsured(graphPath, JSON.stringify(result.graph, null, 2) + "\n");
  writeFileEnsured(reportPath, renderAnalyzeReport(result) + "\n");
  return { dir, mapPath, graphPath, reportPath };
}
