#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { analyzeRepo, writeAnalysisArtifacts } from "./core/analyze.js";
import {
  assessRepo,
  currentFingerprints,
  loadBaseline,
  writeAssessmentArtifacts,
  writeBaseline,
  baselinePath,
  renderPassport,
} from "./core/assess.js";
import { loadConfig, writeConfigIfMissing, CONFIG_REL } from "./core/config.js";
import { generatePrompt, writePromptArtifacts } from "./core/prompt.js";
import { TOOL_VERSION } from "./version.js";
import type { AnalysisResult, Assessment } from "./types.js";

type FlagValue = string | boolean | string[];

interface Parsed {
  positional: string[];
  flags: Record<string, FlagValue>;
}

const BOOLEAN_FLAGS = new Set(["json", "print", "force", "no-baseline", "help", "version", "quiet"]);

function parseOptions(args: string[]): Parsed {
  const positional: string[] = [];
  const flags: Record<string, FlagValue> = {};
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a === "--") {
      positional.push(...args.slice(i + 1));
      break;
    }
    if (a === "-h") {
      flags.help = true;
      continue;
    }
    if (a === "-v") {
      flags.version = true;
      continue;
    }
    if (a.startsWith("--")) {
      const body = a.slice(2);
      const eq = body.indexOf("=");
      let key: string;
      let val: string | boolean;
      if (eq >= 0) {
        key = body.slice(0, eq);
        val = body.slice(eq + 1);
      } else {
        key = body;
        const next = args[i + 1];
        if (!BOOLEAN_FLAGS.has(key) && next !== undefined && !next.startsWith("-")) {
          val = next;
          i++;
        } else {
          val = true;
        }
      }
      const existing = flags[key];
      if (existing === undefined) flags[key] = val;
      else if (Array.isArray(existing)) existing.push(String(val));
      else flags[key] = [String(existing), String(val)];
      continue;
    }
    positional.push(a);
  }
  return { positional, flags };
}

function flagString(p: Parsed, key: string): string | undefined {
  const v = p.flags[key];
  if (typeof v === "string") return v;
  if (Array.isArray(v)) return v[v.length - 1];
  return undefined;
}

function flagList(p: Parsed, key: string): string[] {
  const v = p.flags[key];
  if (v === undefined || typeof v === "boolean") return [];
  return Array.isArray(v) ? v : [v];
}

function hasFlag(p: Parsed, key: string): boolean {
  const v = p.flags[key];
  if (v === undefined) return false;
  if (v === true) return true;
  if (typeof v === "string") return v !== "false" && v !== "0";
  return true;
}

function resolveRoot(p: Parsed, index = 0): string {
  const dir = p.positional[index] ?? process.cwd();
  return path.resolve(dir);
}

function rel(root: string, p: string): string {
  return path.relative(root, p).replace(/\\/g, "/");
}

function printVerdictSummary(a: Assessment, maxLines = 6): void {
  console.log(`Verdict: ${a.verdict} · ${a.blockingCount} blocking · ${a.advisoryCount} advisory · ${a.totals.existingFindings} baseline`);
  for (const f of a.findings.filter((x) => x.blocking).slice(0, maxLines)) {
    const where = f.file ? ` (${f.file}${f.line ? ":" + f.line : ""})` : "";
    console.log(`  ✗ [${f.ruleId}] ${f.message}${where ? "" : ""}`);
  }
  if (a.blockingCount > maxLines) console.log(`  … ${a.blockingCount - maxLines} more blocking findings; see passport`);
}

function helpText(): string {
  return `AutoAtlas ${TOOL_VERSION} — AI-native codebase compiler

USAGE
  atlas <command> [path] [options]

COMMANDS
  init [path] [--force]                 Create .autoatlas/quality.yaml
  analyze [path] [--json]               Scan repo → project.map.json, dependency.graph.json, report.md
  assess [path] [--no-baseline] [--json] Quality findings + Quality Passport (assessment.json, passport.md)
  gate [path] [--no-baseline]           CI gate — exit 0 pass, 1 blocked/unknown, 2 error
  prompt [path] --goal "..." [--module <name>]... [--scope <glob>]...
                                        Auto-generate a task card + prompt
          [--id <id>] [--max-context-chars N] [--print]
  baseline set [path]                   Freeze current findings as baseline
  baseline status [path]                Show baseline size
  version                               Print version
  help                                  Show this help

EXAMPLES
  atlas init .
  atlas analyze .
  atlas assess .
  atlas prompt --goal "Replace billing's import of auth internals with AuthService" --module billing
  atlas gate .
  atlas baseline set .
`;
}

function runInit(p: Parsed): number {
  const root = resolveRoot(p);
  fs.mkdirSync(root, { recursive: true });
  const res = writeConfigIfMissing(root, hasFlag(p, "force"));
  if (res.written) {
    console.log(`✔ wrote ${rel(root, res.path) || CONFIG_REL}`);
    console.log("next: atlas analyze .");
  } else {
    console.log(`• ${rel(root, res.path)} already exists — left untouched (use --force to overwrite)`);
  }
  return 0;
}

function doAnalyze(root: string): { result: AnalysisResult; written: ReturnType<typeof writeAnalysisArtifacts> } {
  const config = loadConfig(root).config;
  const result = analyzeRepo(root, { config });
  const written = writeAnalysisArtifacts(result);
  return { result, written };
}

function runAnalyze(p: Parsed): number {
  const root = resolveRoot(p);
  const { result, written } = doAnalyze(root);
  if (hasFlag(p, "json")) {
    console.log(JSON.stringify(result, null, 2));
    return 0;
  }
  const pm = result.projectMap;
  console.log(`AutoAtlas Analyze — ${pm.repoName}`);
  console.log(`  source files ${pm.stats.sourceFiles} · modules ${pm.stats.modules} · source LOC ${pm.stats.sourceLoc} · tests ${pm.stats.testFiles}`);
  console.log(`  graph ${result.graph.nodes.length} nodes / ${result.graph.edges.length} edges`);
  const top = [...pm.modules].sort((a, b) => b.loc - a.loc).slice(0, 5);
  if (top.length > 0) console.log(`  top modules: ${top.map((m) => `${m.path} (${m.loc} LOC)`).join(", ")}`);
  console.log(`  written: ${rel(root, written.mapPath)}, ${rel(root, written.graphPath)}, ${rel(root, written.reportPath)}`);
  return 0;
}

function runAssessInternal(root: string, noBaseline: boolean): Assessment {
  const loaded = loadConfig(root);
  for (const w of loaded.warnings) console.warn(`warn: ${w}`);
  const analysis = analyzeRepo(root, { config: loaded.config });
  writeAnalysisArtifacts(analysis);
  const baseline = noBaseline ? null : loadBaseline(root);
  const assessment = assessRepo(root, analysis, loaded.config, { baseline });
  writeAssessmentArtifacts(root, assessment);
  return assessment;
}

function runAssess(p: Parsed): number {
  const root = resolveRoot(p);
  const assessment = runAssessInternal(root, hasFlag(p, "no-baseline"));
  if (hasFlag(p, "json")) {
    console.log(JSON.stringify(assessment, null, 2));
    return 0;
  }
  console.log(`AutoAtlas Assess — ${assessment.repoName}`);
  printVerdictSummary(assessment);
  console.log(`  gates: ${assessment.gates.map((g) => `${g.id}=${g.status}`).join(" · ")}`);
  console.log(`  written: ${path.join(".autoatlas", "assessment.json")}, ${path.join(".autoatlas", "passport.md")}`);
  return 0;
}

function runGate(p: Parsed): number {
  const root = resolveRoot(p);
  const assessment = runAssessInternal(root, hasFlag(p, "no-baseline"));
  if (!hasFlag(p, "quiet")) {
    console.log(`AutoAtlas Gate — ${assessment.repoName} @ ${assessment.commit ?? "working-tree"}`);
    printVerdictSummary(assessment, 10);
  }
  return assessment.verdict === "BLOCKED" || assessment.verdict === "UNKNOWN" ? 1 : 0;
}

function runPrompt(p: Parsed): number {
  const root = resolveRoot(p);
  const goal = flagString(p, "goal");
  if (!goal) {
    console.error('error: --goal "<what the AI should change>" is required');
    return 2;
  }
  const loaded = loadConfig(root);
  const analysis = analyzeRepo(root, { config: loaded.config });
  writeAnalysisArtifacts(analysis);
  const maxChar = flagString(p, "max-context-chars");
  const generated = generatePrompt(analysis, loaded.config, {
    goal,
    modules: flagList(p, "module"),
    scopes: flagList(p, "scope"),
    id: flagString(p, "id"),
    maxContextChars: maxChar ? Number(maxChar) : undefined,
  });
  const artifacts = writePromptArtifacts(root, generated);
  if (hasFlag(p, "print")) {
    console.log(generated.prompt);
    return 0;
  }
  const totalChars = generated.included.reduce((n, c) => n + c.chars, 0);
  console.log(`AutoAtlas Prompt — ${generated.id}`);
  console.log(`  ${generated.title}`);
  console.log(`  scope: ${generated.scope.length} file(s) · context: ${generated.included.length} file(s), ${totalChars} chars`);
  console.log(`  task:    ${rel(root, artifacts.taskPath)}`);
  console.log(`  prompt:  ${rel(root, artifacts.promptPath)}`);
  console.log(`  manifest:${rel(root, artifacts.manifestPath)}`);
  console.log("  tip: use --print to print the prompt, then paste it into Claude Code / Codex / Cursor.");
  return 0;
}

function runBaseline(rawArgs: string[]): number {
  const action = rawArgs[0];
  if (!action || action === "--help" || action === "-h") {
    console.log("usage: atlas baseline set [path] | atlas baseline status [path]");
    return action ? 0 : 2;
  }
  const p = parseOptions(rawArgs.slice(1));
  const root = resolveRoot(p);
  if (action === "set") {
    const loaded = loadConfig(root);
    const analysis = analyzeRepo(root, { config: loaded.config });
    const assessment = assessRepo(root, analysis, loaded.config, { baseline: null });
    const saved = writeBaseline(root, currentFingerprints(assessment));
    console.log(`Baseline set: ${assessment.totals.findings} fingerprint(s) → ${rel(root, saved)}`);
    console.log("Future gates treat these as existing and don't block on them.");
    return 0;
  }
  if (action === "status") {
    const b = loadBaseline(root);
    if (!b) console.log(`No baseline at ${rel(root, baselinePath(root))}.`);
    else console.log(`Baseline: ${b.size} fingerprint(s) at ${rel(root, baselinePath(root))}.`);
    return 0;
  }
  console.error(`unknown baseline action "${action}"`);
  return 2;
}

export async function main(argv: string[] = process.argv.slice(2)): Promise<number> {
  if (argv.length === 0 || argv[0] === "help" || argv[0] === "--help" || argv[0] === "-h") {
    console.log(helpText());
    return 0;
  }
  if (argv[0] === "version" || argv[0] === "--version" || argv[0] === "-v") {
    console.log(`autoatlas ${TOOL_VERSION}`);
    return 0;
  }
  const command = argv[0];
  if (command === "baseline") return runBaseline(argv.slice(1));

  const p = parseOptions(argv.slice(1));
  if (hasFlag(p, "help")) {
    console.log(helpText());
    return 0;
  }

  switch (command) {
    case "init":
      return runInit(p);
    case "analyze":
      return runAnalyze(p);
    case "assess":
      return runAssess(p);
    case "gate":
      return runGate(p);
    case "prompt":
      return runPrompt(p);
    default:
      console.error(`error: unknown command "${command}"\n`);
      console.error(helpText());
      return 2;
  }
}

const isEntry =
  typeof process.argv[1] === "string" &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);

if (isEntry) {
  main()
    .then((code) => {
      process.exitCode = code;
    })
    .catch((error: unknown) => {
      console.error(`error: ${error instanceof Error ? error.message : String(error)}`);
      process.exitCode = 2;
    });
}
