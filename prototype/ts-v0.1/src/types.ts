// Core data contracts for AutoAtlas MVP (v0.1).
// Everything is plain JSON-serialisable so it can be diffed and committed.

export type ImportKind = "internal" | "package" | "builtin" | "unresolved";

export interface ImportRef {
  specifier: string;
  line: number;
  kind: ImportKind;
  /** repo-relative POSIX path for internal imports */
  resolved: string | null;
  /** npm package name (for kind === "package") */
  packageName?: string;
  typeOnly?: boolean;
}

export interface FunctionComplexity {
  name: string;
  line: number;
  complexity: number;
  lines: number;
}

export interface FileInfo {
  path: string;
  language: string;
  loc: number;
  bytes: number;
  moduleId: string;
  isTest: boolean;
  isEntry: boolean;
  imports: ImportRef[];
  exports: string[];
  functions: FunctionComplexity[];
}

export interface ModuleInfo {
  id: string;
  /** directory relative to repo root, "." for root-level files */
  path: string;
  /** short display name (last path segment, or "(root)") */
  name: string;
  files: string[];
  loc: number;
  fanIn: number;
  fanOut: number;
}

export interface PackageDecl {
  name: string;
  range: string;
  section: "dependencies" | "devDependencies" | "peerDependencies" | "optionalDependencies";
}

export interface ProjectMap {
  schemaVersion: "0.1";
  generatedAt: string;
  repoName: string;
  commit: string | null;
  stats: {
    filesScanned: number;
    sourceFiles: number;
    testFiles: number;
    loc: number;
    sourceLoc: number;
    modules: number;
  };
  languages: Record<string, number>;
  modules: ModuleInfo[];
  files: FileInfo[];
  packages: PackageDecl[];
  resolution: {
    tsconfigPathAliases: boolean;
    unresolvedInternalImports: number;
    notes: string[];
  };
}

export interface GraphNode {
  id: string;
  type: "module" | "package";
  name: string;
  layer: "code" | "package";
  meta?: Record<string, unknown>;
}

export interface GraphEdge {
  from: string;
  to: string;
  type: "imports" | "depends_on";
  confidence: "observed";
  count: number;
  evidence: string;
}

export interface DependencyGraph {
  schemaVersion: "0.1";
  generatedAt: string;
  nodes: GraphNode[];
  edges: GraphEdge[];
  coverage: {
    code: boolean;
    package: boolean;
    service: boolean;
    config: boolean;
    gaps: string[];
  };
}

export interface AnalysisResult {
  root: string;
  projectMap: ProjectMap;
  graph: DependencyGraph;
}

export type GateMode = "block" | "warn" | "off";
export type Severity = "critical" | "high" | "medium" | "low" | "info";

export interface Finding {
  id: string;
  fingerprint: string;
  ruleId: string;
  dimension: string;
  severity: Severity;
  title: string;
  message: string;
  file?: string;
  line?: number;
  evidence?: string;
  remediation?: string;
  freshness: "new" | "existing";
  blocking: boolean;
}

export interface GateSummary {
  id: string;
  mode: GateMode;
  status: "pass" | "fail" | "warn" | "off";
  blocking: number;
  advisory: number;
}

export interface DimensionSummary {
  id: string;
  name: string;
  status: "checked" | "partial" | "not_run";
  summary: string;
}

export type Verdict = "PASS" | "PASS_WITH_ADVISORY" | "BLOCKED" | "UNKNOWN";

export interface Assessment {
  schemaVersion: "0.1";
  generatedAt: string;
  repoName: string;
  commit: string | null;
  verdict: Verdict;
  blockingCount: number;
  advisoryCount: number;
  totals: { findings: number; newFindings: number; existingFindings: number };
  gates: GateSummary[];
  dimensions: DimensionSummary[];
  metrics: {
    filesScanned: number;
    sourceFiles: number;
    modules: number;
    sourceLoc: number;
    testFiles: number;
    testFileRatio: number;
    cycles: number;
    boundaryViolations: number;
    maxFileLines: number;
    maxComplexity: number;
    declaredDependencies: number;
    importedPackages: number;
    undeclaredPackages: number;
    unusedDependencies: number;
    secretSuspicions: number;
  };
  findings: Finding[];
  unknowns: string[];
  provenance: {
    tool: "autoatlas";
    version: string;
    profile: string;
    baselineUsed: boolean;
    analysisGeneratedAt: string;
  };
}
