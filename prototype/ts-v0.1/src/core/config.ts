import fs from "node:fs";
import path from "node:path";
import YAML from "yaml";
import type { GateMode } from "../types.js";

export const AUTODIR = ".autoatlas";
export const CONFIG_REL = ".autoatlas/quality.yaml";

export const GATE_KEYS = [
  "cycles",
  "boundary",
  "missingInternalImport",
  "undeclaredDependency",
  "largeFile",
  "highComplexity",
  "secret",
  "unusedDependency",
  "moduleWithoutTests",
] as const;

export type GateKey = (typeof GATE_KEYS)[number];

export interface BoundaryRule {
  id: string;
  /** glob over the importing file's repo-relative path */
  from: string;
  /** globs over the imported file's repo-relative path */
  deny: string[];
  message?: string;
}

export interface AtlasConfig {
  schemaVersion: string;
  profile: string;
  exclude: string[];
  thresholds: {
    maxFileLines: number;
    maxCyclomaticComplexity: number;
  };
  architecture: {
    boundaries: BoundaryRule[];
  };
  gates: Record<GateKey, GateMode>;
}

export const DEFAULT_CONFIG: AtlasConfig = {
  schemaVersion: "0.1",
  profile: "web-app",
  exclude: [],
  thresholds: {
    maxFileLines: 400,
    maxCyclomaticComplexity: 15,
  },
  architecture: {
    boundaries: [],
  },
  gates: {
    cycles: "block",
    boundary: "block",
    missingInternalImport: "block",
    undeclaredDependency: "block",
    largeFile: "warn",
    highComplexity: "warn",
    secret: "block",
    unusedDependency: "warn",
    moduleWithoutTests: "off",
  },
};

const VALID_MODES = new Set<GateMode>(["block", "warn", "off"]);

function asStringArray(value: unknown): string[] {
  if (Array.isArray(value)) return value.filter((v): v is string => typeof v === "string");
  if (typeof value === "string") return [value];
  return [];
}

function normalizeBoundary(raw: unknown, index: number): BoundaryRule | null {
  if (!raw || typeof raw !== "object") return null;
  const r = raw as Record<string, unknown>;
  const from = typeof r.from === "string" ? r.from : "";
  const deny = asStringArray(r.deny ?? r.to);
  if (!from || deny.length === 0) return null;
  return {
    id: typeof r.id === "string" && r.id.length > 0 ? r.id : `boundary-${index + 1}`,
    from,
    deny,
    message: typeof r.message === "string" ? r.message : undefined,
  };
}

export interface LoadedConfig {
  config: AtlasConfig;
  exists: boolean;
  path: string;
  warnings: string[];
}

export function loadConfig(root: string): LoadedConfig {
  const configPath = path.join(root, CONFIG_REL);
  const warnings: string[] = [];
  if (!fs.existsSync(configPath)) {
    return { config: structuredClone(DEFAULT_CONFIG), exists: false, path: configPath, warnings };
  }

  let raw: Record<string, unknown>;
  try {
    const parsed = YAML.parse(fs.readFileSync(configPath, "utf8"));
    raw = parsed && typeof parsed === "object" ? (parsed as Record<string, unknown>) : {};
  } catch (error) {
    throw new Error(`Failed to parse ${CONFIG_REL}: ${(error as Error).message}`);
  }

  const thresholds = { ...DEFAULT_CONFIG.thresholds };
  if (raw.thresholds && typeof raw.thresholds === "object") {
    const t = raw.thresholds as Record<string, unknown>;
    if (typeof t.maxFileLines === "number") thresholds.maxFileLines = t.maxFileLines;
    if (typeof t.maxCyclomaticComplexity === "number") thresholds.maxCyclomaticComplexity = t.maxCyclomaticComplexity;
  }

  const gates: Record<GateKey, GateMode> = { ...DEFAULT_CONFIG.gates };
  if (raw.gates && typeof raw.gates === "object") {
    for (const key of GATE_KEYS) {
      const value = (raw.gates as Record<string, unknown>)[key];
      if (value === undefined) continue;
      if (VALID_MODES.has(value as GateMode)) gates[key] = value as GateMode;
      else warnings.push(`gates.${key} has invalid mode "${String(value)}"; using default "${gates[key]}"`);
    }
    for (const unknownKey of Object.keys(raw.gates as Record<string, unknown>)) {
      if (!(GATE_KEYS as readonly string[]).includes(unknownKey)) {
        warnings.push(`unknown gate "${unknownKey}" ignored`);
      }
    }
  }

  const boundaries: BoundaryRule[] = [];
  const arch = raw.architecture as Record<string, unknown> | undefined;
  if (arch && Array.isArray(arch.boundaries)) {
    arch.boundaries.forEach((b, i) => {
      const norm = normalizeBoundary(b, i);
      if (norm) boundaries.push(norm);
      else warnings.push(`architecture.boundaries[${i}] ignored (needs from + deny)`);
    });
  }

  const config: AtlasConfig = {
    schemaVersion: typeof raw.schemaVersion === "string" ? raw.schemaVersion : DEFAULT_CONFIG.schemaVersion,
    profile: typeof raw.profile === "string" ? raw.profile : DEFAULT_CONFIG.profile,
    exclude: asStringArray(raw.exclude),
    thresholds,
    architecture: { boundaries },
    gates,
  };
  return { config, exists: true, path: configPath, warnings };
}

export function configTemplate(): string {
  return [
    "# AutoAtlas quality policy — commit this file with your repo.",
    "# Docs: see QUALITY_CI_INTEGRATION_SPEC.md in the AutoAtlas repo.",
    'schemaVersion: "0.1"',
    "profile: web-app",
    "",
    "# Extra exclude globs (repo-relative, POSIX). node_modules / dist / .autoatlas are always excluded.",
    "exclude: []",
    "",
    "thresholds:",
    "  maxFileLines: 400",
    "  maxCyclomaticComplexity: 15",
    "",
    "architecture:",
    "  boundaries: []",
    "  # - id: billing-no-auth-internal",
    '  #   from: "src/billing/**"',
    '  #   deny: ["src/auth/internal/**"]',
    '  #   message: "billing must use the public auth API, not internals"',
    "",
    "# gate modes: block | warn | off",
    "gates:",
    "  cycles: block",
    "  boundary: block",
    "  missingInternalImport: block",
    "  undeclaredDependency: block",
    "  largeFile: warn",
    "  highComplexity: warn",
    "  secret: block",
    "  unusedDependency: warn",
    "  moduleWithoutTests: off",
    "",
  ].join("\n");
}

export function writeConfigIfMissing(root: string, force = false): { written: boolean; path: string } {
  const target = path.join(root, CONFIG_REL);
  if (fs.existsSync(target) && !force) return { written: false, path: target };
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, configTemplate(), "utf8");
  return { written: true, path: target };
}
