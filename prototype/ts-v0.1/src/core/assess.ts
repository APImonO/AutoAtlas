import fs from "node:fs";
import path from "node:path";
import picomatch from "picomatch";
import type {
  AnalysisResult,
  Assessment,
  DimensionSummary,
  Finding,
  GateMode,
  GateSummary,
  Severity,
} from "../types.js";
import { AUTODIR, GATE_KEYS, type AtlasConfig, type GateKey } from "./config.js";
import { findFileCycles } from "./graph.js";
import { shortHash, todayIso, readJsonIfExists, writeFileEnsured } from "./util.js";
import { TOOL_NAME, TOOL_VERSION } from "../version.js";

export const BASELINE_REL = ".autoatlas/baseline.json";

export function baselinePath(root: string): string {
  return path.join(root, BASELINE_REL);
}

export function loadBaseline(root: string): Set<string> | null {
  const raw = readJsonIfExists<{ fingerprints?: string[] }>(baselinePath(root));
  if (!raw || !Array.isArray(raw.fingerprints)) return null;
  return new Set(raw.fingerprints);
}

export function writeBaseline(root: string, fingerprints: string[]): string {
  const target = baselinePath(root);
  const unique = [...new Set(fingerprints)].sort();
  writeFileEnsured(
    target,
    JSON.stringify({ schemaVersion: "0.1", createdAt: todayIso(), fingerprints: unique }, null, 2) + "\n",
  );
  return target;
}

const SECRET_PATTERNS: Array<{ name: string; regex: RegExp }> = [
  { name: "aws-access-key", regex: /\bAKIA[0-9A-Z]{16}\b/g },
  { name: "stripe-secret-key", regex: /\bsk_(?:live|test)_[0-9A-Za-z]{16,}\b/g },
  { name: "github-token", regex: /\bgh[pousr]_[A-Za-z0-9]{30,}\b/g },
  { name: "private-key", regex: /-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/g },
  { name: "openai-api-key", regex: /\bsk-[A-Za-z0-9_-]{20,}\b/g },
];

const SEVERITY_RANK: Record<Severity, number> = { critical: 0, high: 1, medium: 2, low: 3, info: 4 };

export interface AssessOptions {
  baseline?: Set<string> | null;
  generatedAt?: string;
}

interface FindingInput {
  ruleId: GateKey;
  dimension: string;
  severity: Severity;
  title: string;
  message: string;
  fingerprint: string;
  file?: string;
  line?: number;
  evidence?: string;
  remediation?: string;
}

export function assessRepo(
  root: string,
  analysis: AnalysisResult,
  config: AtlasConfig,
  options: AssessOptions = {},
): Assessment {
  const pm = analysis.projectMap;
  const graph = analysis.graph;
  const baseline = options.baseline ?? null;
  const generatedAt = options.generatedAt ?? todayIso();
  const absRoot = path.resolve(root);
  const hasPackageJson = fs.existsSync(path.join(absRoot, "package.json"));

  const modeOf = (key: GateKey): GateMode => config.gates[key] ?? "off";
  const findings: Finding[] = [];
  const rawCounts = { cycles: 0, boundary: 0, missingInternalImport: 0, undeclaredDependency: 0, largeFile: 0, highComplexity: 0, secret: 0, unusedDependency: 0, moduleWithoutTests: 0 };

  const addFinding = (input: FindingInput): void => {
    const mode = modeOf(input.ruleId);
    if (mode === "off") return;
    const freshness: Finding["freshness"] = baseline?.has(input.fingerprint) ? "existing" : "new";
    const blocking = mode === "block" && freshness === "new";
    findings.push({
      id: `F-${shortHash(input.fingerprint, 8)}`,
      fingerprint: input.fingerprint,
      ruleId: input.ruleId,
      dimension: input.dimension,
      severity: input.severity,
      title: input.title,
      message: input.message,
      ...(input.file !== undefined ? { file: input.file } : {}),
      ...(input.line !== undefined ? { line: input.line } : {}),
      ...(input.evidence !== undefined ? { evidence: input.evidence } : {}),
      ...(input.remediation !== undefined ? { remediation: input.remediation } : {}),
      freshness,
      blocking,
    });
  };

  // --- architecture: circular dependencies (file granularity) ---
  const cycles = findFileCycles(pm.files);
  rawCounts.cycles = cycles.length;
  for (const cycle of cycles) {
    const first = cycle.files[0];
    const firstFile = pm.files.find((f) => f.path === first);
    const culprit = firstFile?.imports.find(
      (i) => i.kind === "internal" && i.resolved && cycle.files.includes(i.resolved),
    );
    addFinding({
      ruleId: "cycles",
      dimension: "architecture",
      severity: "high",
      title: "Circular dependency",
      message: `Circular dependency detected: ${cycle.files.join(" ↔ ")}`,
      file: first,
      line: culprit?.line,
      evidence: culprit ? `${first}:${culprit.line} imports ${culprit.specifier}` : first,
      fingerprint: `cycle:${cycle.files.join("|")}`,
      remediation: "Break the cycle by extracting a shared contract, inverting one dependency through an interface, or moving shared types to a lower layer.",
    });
  }

  // --- architecture: boundary rules ---
  const boundaries = config.architecture.boundaries.map((rule) => ({
    ...rule,
    fromMatch: picomatch(rule.from, { dot: true }),
    denyMatch: rule.deny.map((g) => picomatch(g, { dot: true })),
  }));
  for (const file of pm.files) {
    for (const imp of file.imports) {
      if (imp.kind !== "internal" || !imp.resolved) continue;
      for (const rule of boundaries) {
        if (!rule.fromMatch(file.path)) continue;
        const hit = rule.denyMatch.some((m) => m(imp.resolved!));
        if (!hit) continue;
        rawCounts.boundary += 1;
        addFinding({
          ruleId: "boundary",
          dimension: "architecture",
          severity: "high",
          title: `Boundary violation (${rule.id})`,
          message: `${file.path} imports ${imp.resolved}, which is denied by boundary "${rule.id}".${rule.message ? ` ${rule.message}` : ""}`,
          file: file.path,
          line: imp.line,
          evidence: `${file.path}:${imp.line} → ${imp.specifier} (${imp.resolved})`,
          fingerprint: `boundary:${rule.id}:${file.path}:${imp.resolved}`,
          remediation: "Depend on the boundary's public API instead, or move the shared contract to an allowed package.",
        });
      }
    }
  }

  // --- correctness: unresolved internal imports ---
  for (const file of pm.files) {
    for (const imp of file.imports) {
      if (imp.kind !== "unresolved") continue;
      rawCounts.missingInternalImport += 1;
      addFinding({
        ruleId: "missingInternalImport",
        dimension: "correctness",
        severity: "high",
        title: "Unresolved internal import",
        message: `Cannot resolve internal import "${imp.specifier}" from ${file.path}.`,
        file: file.path,
        line: imp.line,
        evidence: `${file.path}:${imp.line} imports ${imp.specifier}`,
        fingerprint: `missing-internal:${file.path}:${imp.specifier}`,
        remediation: "Fix the import path, create the missing module, or remove the import.",
      });
    }
  }

  // --- dependencies: undeclared imported packages ---
  const declared = new Set(pm.packages.map((p) => p.name));
  const importedPackages = new Set<string>();
  const undeclaredFirst = new Map<string, { file: string; line: number; count: number }>();
  for (const file of pm.files) {
    for (const imp of file.imports) {
      if (imp.kind !== "package" || !imp.packageName) continue;
      importedPackages.add(imp.packageName);
      if (declared.has(imp.packageName)) continue;
      const current = undeclaredFirst.get(imp.packageName);
      if (current) current.count += 1;
      else undeclaredFirst.set(imp.packageName, { file: file.path, line: imp.line, count: 1 });
    }
  }
  if (hasPackageJson) {
    for (const [pkgName, info] of [...undeclaredFirst.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
      rawCounts.undeclaredDependency += 1;
      addFinding({
        ruleId: "undeclaredDependency",
        dimension: "dependencies",
        severity: "high",
        title: "Undeclared package dependency",
        message: `Package "${pkgName}" is imported ${info.count} time(s) but is not declared in package.json.`,
        file: info.file,
        line: info.line,
        evidence: `${info.file}:${info.line} imports ${pkgName}`,
        fingerprint: `undeclared-dep:${pkgName}`,
        remediation: `Confirm "${pkgName}" is a real, trusted package; declare it in the right section of package.json, or replace it with an existing dependency.`,
      });
    }
  }

  // --- architecture: large files ---
  for (const file of pm.files) {
    if (file.loc > config.thresholds.maxFileLines) {
      rawCounts.largeFile += 1;
      addFinding({
        ruleId: "largeFile",
        dimension: "architecture",
        severity: "medium",
        title: "Large source file",
        message: `${file.path} has ${file.loc} lines (limit ${config.thresholds.maxFileLines}).`,
        file: file.path,
        evidence: `${file.path}: ${file.loc} LOC`,
        fingerprint: `large-file:${file.path}`,
        remediation: "Split responsibilities into smaller modules before adding more logic to this file.",
      });
    }
  }

  // --- architecture: high cyclomatic complexity ---
  let maxComplexity = 0;
  for (const file of pm.files) {
    for (const fn of file.functions) {
      if (fn.complexity > maxComplexity) maxComplexity = fn.complexity;
      if (fn.complexity > config.thresholds.maxCyclomaticComplexity) {
        rawCounts.highComplexity += 1;
        addFinding({
          ruleId: "highComplexity",
          dimension: "architecture",
          severity: "medium",
          title: "High cyclomatic complexity",
          message: `Function "${fn.name}" in ${file.path}:${fn.line} has cyclomatic complexity ${fn.complexity} (limit ${config.thresholds.maxCyclomaticComplexity}).`,
          file: file.path,
          line: fn.line,
          evidence: `${file.path}:${fn.line} ${fn.name} complexity=${fn.complexity}`,
          fingerprint: `complexity:${file.path}:${fn.name}`,
          remediation: "Split the function into smaller pieces with clear responsibilities, and cover the branches with tests.",
        });
      }
    }
  }

  // --- security: obvious hard-coded secrets ---
  for (const file of pm.files) {
    let text: string;
    try {
      text = fs.readFileSync(path.join(absRoot, file.path), "utf8");
    } catch {
      continue;
    }
    for (const pattern of SECRET_PATTERNS) {
      pattern.regex.lastIndex = 0;
      let match: RegExpExecArray | null;
      while ((match = pattern.regex.exec(text)) !== null) {
        const line = text.slice(0, match.index).split("\n").length;
        rawCounts.secret += 1;
        addFinding({
          ruleId: "secret",
          dimension: "security",
          severity: "high",
          title: "Possible hard-coded secret",
          message: `Possible ${pattern.name} detected in ${file.path}:${line}.`,
          file: file.path,
          line,
          evidence: `${file.path}:${line} (matched ${pattern.name}; value withheld)`,
          fingerprint: `secret:${file.path}:${pattern.name}:${line}`,
          remediation: "Remove the secret from source, rotate it, and load it from an environment variable or secret manager.",
        });
      }
    }
  }

  // --- dependencies: unused runtime dependencies ---
  if (hasPackageJson) {
    const usedPackages = new Set(importedPackages);
    for (const dep of pm.packages.filter((p) => p.section === "dependencies")) {
      if (usedPackages.has(dep.name)) continue;
      rawCounts.unusedDependency += 1;
      addFinding({
        ruleId: "unusedDependency",
        dimension: "dependencies",
        severity: "low",
        title: "Unused runtime dependency",
        message: `Dependency "${dep.name}" is declared in dependencies but never imported by scanned source files.`,
        evidence: `package.json dependencies.${dep.name}`,
        fingerprint: `unused-dep:${dep.name}`,
        remediation: "Remove the dependency if it is truly unused, or document why it is loaded dynamically / via a script.",
      });
    }
  }

  // --- test-strength: modules without test files (opt-in) ---
  for (const m of pm.modules) {
    const moduleFiles = pm.files.filter((f) => f.moduleId === m.id);
    const hasTests = moduleFiles.some((f) => f.isTest);
    const hasSource = moduleFiles.some((f) => !f.isTest);
    if (!hasSource || hasTests) continue;
    rawCounts.moduleWithoutTests += 1;
    addFinding({
      ruleId: "moduleWithoutTests",
      dimension: "test-strength",
      severity: "low",
      title: "Module without tests",
      message: `Module "${m.path}" has no test file.`,
      fingerprint: `module-without-tests:${m.id}`,
      remediation: "Add focused tests for the module's public behaviour.",
    });
  }

  // --- verdict & counts ---
  const blockingCount = findings.filter((f) => f.blocking).length;
  const advisoryCount = findings.length - blockingCount;
  const newFindings = findings.filter((f) => f.freshness === "new").length;
  const existingFindings = findings.length - newFindings;

  let verdict: Assessment["verdict"];
  if (pm.stats.sourceFiles === 0) verdict = "UNKNOWN";
  else if (blockingCount > 0) verdict = "BLOCKED";
  else if (findings.length > 0) verdict = "PASS_WITH_ADVISORY";
  else verdict = "PASS";

  const gatesSummary: GateSummary[] = GATE_KEYS.map((id) => {
    const mode = modeOf(id);
    const related = findings.filter((f) => f.ruleId === id);
    const blocking = related.filter((f) => f.blocking).length;
    let status: GateSummary["status"];
    if (mode === "off") status = "off";
    else if (blocking > 0) status = "fail";
    else if (related.length > 0) status = "warn";
    else status = "pass";
    return { id, mode, status, blocking, advisory: related.length - blocking };
  });

  const testFiles = pm.stats.testFiles;
  const testFileRatio = pm.stats.sourceFiles === 0 ? 0 : Number((testFiles / pm.stats.sourceFiles).toFixed(3));

  const dimensions: DimensionSummary[] = [
    {
      id: "correctness",
      name: "构建与正确性",
      status: "partial",
      summary: "Static import resolution only; build, typecheck and tests were not executed in v0.1.",
    },
    {
      id: "security",
      name: "安全",
      status: "partial",
      summary: "Secret pattern scan only; SAST, SCA vulnerability and license scans are not run in v0.1.",
    },
    {
      id: "test-strength",
      name: "测试强度",
      status: "partial",
      summary: `Test files: ${testFiles} (ratio ${testFileRatio}); coverage and mutation score were not measured.`,
    },
    {
      id: "architecture",
      name: "架构与复杂度",
      status: "checked",
      summary: "Cycles, boundary rules, file size and cyclomatic complexity were checked.",
    },
    {
      id: "dependencies",
      name: "依赖与供应链",
      status: "partial",
      summary: "Declared / undeclared / unused package checks only; package existence, CVE and license checks are not run.",
    },
    {
      id: "ai-risk",
      name: "AI 专项",
      status: "partial",
      summary: "Undeclared dependency signals are covered; scope creep, test weakening and provenance are not measured in v0.1.",
    },
    { id: "performance", name: "性能与体验", status: "not_run", summary: "Not measured in v0.1." },
    { id: "delivery", name: "交付与运行", status: "not_run", summary: "Not measured in v0.1." },
  ];

  const unknowns: string[] = [];
  if (pm.stats.sourceFiles === 0) unknowns.push("No TypeScript/JavaScript source files were found; nothing could be assessed.");
  unknowns.push("Build, typecheck, unit tests and coverage were not executed (static assessment only).");
  unknowns.push("SAST (beyond secret patterns), dependency vulnerability / license / package-existence checks are not enabled in v0.1.");
  unknowns.push("Runtime dependency, service topology and config layers were not assessed.");
  if (!hasPackageJson) unknowns.push("No package.json found; undeclared / unused dependency checks were skipped.");

  // deterministic ordering: blocking first, then severity, then file/line/rule
  findings.sort((a, b) => {
    if (a.blocking !== b.blocking) return a.blocking ? -1 : 1;
    if (SEVERITY_RANK[a.severity] !== SEVERITY_RANK[b.severity]) return SEVERITY_RANK[a.severity] - SEVERITY_RANK[b.severity];
    return `${a.file ?? ""}:${a.line ?? 0}:${a.ruleId}:${a.fingerprint}`.localeCompare(
      `${b.file ?? ""}:${b.line ?? 0}:${b.ruleId}:${b.fingerprint}`,
    );
  });

  const maxFileLines = pm.files.reduce((m, f) => Math.max(m, f.loc), 0);

  return {
    schemaVersion: "0.1",
    generatedAt,
    repoName: pm.repoName,
    commit: pm.commit,
    verdict,
    blockingCount,
    advisoryCount,
    totals: { findings: findings.length, newFindings, existingFindings },
    gates: gatesSummary,
    dimensions,
    metrics: {
      filesScanned: pm.stats.filesScanned,
      sourceFiles: pm.stats.sourceFiles,
      modules: pm.stats.modules,
      sourceLoc: pm.stats.sourceLoc,
      testFiles,
      testFileRatio,
      cycles: rawCounts.cycles,
      boundaryViolations: rawCounts.boundary,
      maxFileLines,
      maxComplexity,
      declaredDependencies: pm.packages.length,
      importedPackages: importedPackages.size,
      undeclaredPackages: undeclaredFirst.size,
      unusedDependencies: rawCounts.unusedDependency,
      secretSuspicions: rawCounts.secret,
    },
    findings,
    unknowns,
    provenance: {
      tool: TOOL_NAME,
      version: TOOL_VERSION,
      profile: config.profile,
      baselineUsed: baseline !== null,
      analysisGeneratedAt: pm.generatedAt,
    },
  };
}

export function renderPassport(a: Assessment): string {
  const lines: string[] = [];
  lines.push(`# AutoAtlas Quality Passport — ${a.repoName}`);
  lines.push("");
  lines.push(`**Verdict: ${a.verdict}** · ${a.blockingCount} blocking · ${a.advisoryCount} advisory · ${a.totals.existingFindings} baseline`);
  lines.push("");
  lines.push(`- generated: ${a.generatedAt}`);
  lines.push(`- commit: ${a.commit ?? "n/a"}`);
  lines.push(`- profile: ${a.provenance.profile}`);
  lines.push(`- baseline used: ${a.provenance.baselineUsed ? "yes" : "no"}`);
  lines.push("");
  lines.push("## Gates", "");
  lines.push("| Gate | Mode | Status | Blocking | Advisory |", "|---|---|---|---:|---:|");
  for (const g of a.gates) lines.push(`| ${g.id} | ${g.mode} | ${g.status} | ${g.blocking} | ${g.advisory} |`);
  lines.push("");
  lines.push("## Metrics", "");
  lines.push("| Metric | Value |", "|---|---|");
  for (const [k, v] of Object.entries(a.metrics)) lines.push(`| ${k} | ${v} |`);
  lines.push("");

  const blocking = a.findings.filter((f) => f.blocking);
  lines.push("## Blocking findings", "");
  if (blocking.length === 0) lines.push("_None._");
  for (const f of blocking) {
    lines.push(`- **${f.ruleId}** · ${f.severity} · ${f.title}`);
    lines.push(`  - ${f.message}`);
    if (f.evidence) lines.push(`  - evidence: \`${f.evidence}\``);
    if (f.remediation) lines.push(`  - fix: ${f.remediation}`);
    lines.push(`  - id: \`${f.id}\` · fingerprint: \`${f.fingerprint}\``);
  }
  lines.push("");
  lines.push("## Advisory findings", "");
  const advisory = a.findings.filter((f) => !f.blocking);
  if (advisory.length === 0) lines.push("_None._");
  for (const f of advisory) {
    const where = f.file ? ` \`${f.file}${f.line ? ":" + f.line : ""}\`` : "";
    lines.push(`- **${f.ruleId}** · ${f.severity} · ${f.freshness}${where} — ${f.message}`);
  }
  lines.push("");
  lines.push("## Unknowns / not measured", "");
  for (const u of a.unknowns) lines.push(`- ${u}`);
  lines.push("");
  lines.push("## Dimensions", "");
  for (const d of a.dimensions) lines.push(`- **${d.name}** (${d.status}): ${d.summary}`);
  lines.push("");
  lines.push("## Reproduce", "");
  lines.push("```bash");
  lines.push("atlas analyze . && atlas assess .");
  lines.push("```");
  lines.push("");
  return lines.join("\n");
}

export function writeAssessmentArtifacts(root: string, assessment: Assessment): { jsonPath: string; passportPath: string } {
  const dir = path.join(root, AUTODIR);
  const jsonPath = path.join(dir, "assessment.json");
  const passportPath = path.join(dir, "passport.md");
  writeFileEnsured(jsonPath, JSON.stringify(assessment, null, 2) + "\n");
  writeFileEnsured(passportPath, renderPassport(assessment) + "\n");
  return { jsonPath, passportPath };
}

/** Fingerprints of all findings in a fresh (no-baseline) assessment — for `atlas baseline set`. */
export function currentFingerprints(assessment: Assessment): string[] {
  return assessment.findings.map((f) => f.fingerprint);
}
