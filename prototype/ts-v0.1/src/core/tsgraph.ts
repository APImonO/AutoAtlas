import path from "node:path";
import ts from "typescript";
import type { FunctionComplexity, ImportKind } from "../types.js";
import { SOURCE_EXTENSIONS } from "./util.js";

export interface RawImport {
  specifier: string;
  line: number;
  typeOnly: boolean;
}

export interface ParsedSource {
  imports: RawImport[];
  exports: string[];
  functions: FunctionComplexity[];
}

export interface PathAlias {
  pattern: string;
  targets: string[];
  baseDir: string;
}

export interface TsconfigInfo {
  loaded: boolean;
  aliases: PathAlias[];
}

/** Read tsconfig.json (if any) only to obtain compilerOptions.paths. */
export function loadTsconfigInfo(root: string): TsconfigInfo {
  const tsconfigPath = path.join(root, "tsconfig.json");
  try {
    const read = ts.readConfigFile(tsconfigPath, ts.sys.readFile);
    if (read.error || !read.config) return { loaded: false, aliases: [] };
    const parsed = ts.parseJsonConfigFileContent(read.config, ts.sys, root);
    const options = parsed.options;
    const aliases: PathAlias[] = [];
    const paths = options.paths as Record<string, string[]> | undefined;
    if (paths) {
      const baseDir = path.resolve(root, options.baseUrl ?? ".");
      for (const [pattern, targets] of Object.entries(paths)) {
        aliases.push({ pattern, targets: [...targets], baseDir });
      }
    }
    return { loaded: true, aliases };
  } catch {
    return { loaded: false, aliases: [] };
  }
}

function scriptKindFor(filePath: string): ts.ScriptKind {
  const ext = path.extname(filePath).toLowerCase();
  if (ext === ".tsx") return ts.ScriptKind.TSX;
  if (ext === ".jsx") return ts.ScriptKind.JSX;
  if (ext === ".js" || ext === ".mjs" || ext === ".cjs") return ts.ScriptKind.JS;
  if (ext === ".json") return ts.ScriptKind.JSON;
  return ts.ScriptKind.TS;
}

function lineOf(sf: ts.SourceFile, pos: number): number {
  return sf.getLineAndCharacterOfPosition(pos).line + 1;
}

const DECISION_KINDS = new Set<ts.SyntaxKind>([
  ts.SyntaxKind.IfStatement,
  ts.SyntaxKind.ConditionalExpression,
  ts.SyntaxKind.ForStatement,
  ts.SyntaxKind.ForInStatement,
  ts.SyntaxKind.ForOfStatement,
  ts.SyntaxKind.WhileStatement,
  ts.SyntaxKind.DoStatement,
  ts.SyntaxKind.CaseClause,
  ts.SyntaxKind.CatchClause,
]);

function isFunctionLike(node: ts.Node): boolean {
  return (
    ts.isFunctionDeclaration(node) ||
    ts.isFunctionExpression(node) ||
    ts.isArrowFunction(node) ||
    ts.isMethodDeclaration(node) ||
    ts.isConstructorDeclaration(node) ||
    ts.isGetAccessorDeclaration(node) ||
    ts.isSetAccessorDeclaration(node)
  );
}

/** McCabe cyclomatic complexity for a single function, ignoring nested functions. */
function complexityOf(fn: ts.Node): number {
  let score = 1;
  const visit = (node: ts.Node) => {
    if (node !== fn && isFunctionLike(node)) return; // nested function is measured separately
    if (DECISION_KINDS.has(node.kind)) score += 1;
    if (
      ts.isBinaryExpression(node) &&
      (node.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken ||
        node.operatorToken.kind === ts.SyntaxKind.BarBarToken ||
        node.operatorToken.kind === ts.SyntaxKind.QuestionQuestionToken)
    ) {
      score += 1;
    }
    ts.forEachChild(node, visit);
  };
  ts.forEachChild(fn, visit);
  return score;
}

function exportedName(node: ts.Node): string | null {
  const mods = ts.canHaveModifiers(node) ? ts.getModifiers(node) : undefined;
  const hasExport = mods?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword) ?? false;
  if (!hasExport) return null;
  if (
    ts.isFunctionDeclaration(node) ||
    ts.isClassDeclaration(node) ||
    ts.isInterfaceDeclaration(node) ||
    ts.isTypeAliasDeclaration(node) ||
    ts.isEnumDeclaration(node)
  ) {
    return node.name?.text ?? "default";
  }
  return null;
}

function collectBindingNames(name: ts.BindingName, out: string[]): void {
  if (ts.isIdentifier(name)) {
    out.push(name.text);
  } else if (ts.isObjectBindingPattern(name) || ts.isArrayBindingPattern(name)) {
    for (const el of name.elements) {
      if (ts.isOmittedExpression(el)) continue;
      collectBindingNames(el.name, out);
    }
  }
}

export function parseSourceText(filePath: string, text: string): ParsedSource {
  const sf = ts.createSourceFile(filePath, text, ts.ScriptTarget.Latest, true, scriptKindFor(filePath));
  const imports: RawImport[] = [];
  const exports: string[] = [];
  const functions: FunctionComplexity[] = [];

  const addImport = (specifier: string, pos: number, typeOnly: boolean) => {
    imports.push({ specifier, line: lineOf(sf, pos), typeOnly });
  };

  const addExport = (name: string) => {
    if (name && name !== "*") exports.push(name);
  };

  const visit = (node: ts.Node): void => {
    if (ts.isImportDeclaration(node) && ts.isStringLiteral(node.moduleSpecifier)) {
      addImport(node.moduleSpecifier.text, node.moduleSpecifier.getStart(sf), Boolean(node.importClause?.isTypeOnly));
    } else if (ts.isExportDeclaration(node)) {
      if (node.moduleSpecifier && ts.isStringLiteral(node.moduleSpecifier)) {
        addImport(node.moduleSpecifier.text, node.moduleSpecifier.getStart(sf), node.isTypeOnly);
      }
      if (node.exportClause && ts.isNamedExports(node.exportClause)) {
        for (const el of node.exportClause.elements) addExport(el.name.text);
      } else if (node.exportClause && ts.isNamespaceExport(node.exportClause)) {
        addExport(node.exportClause.name.text);
      }
    } else if (ts.isExportAssignment(node)) {
      addExport("default");
    } else if (ts.isCallExpression(node)) {
      // dynamic import("x") and require("x")
      if (
        (node.expression.kind === ts.SyntaxKind.ImportKeyword ||
          (ts.isIdentifier(node.expression) && node.expression.text === "require")) &&
        node.arguments.length > 0 &&
        ts.isStringLiteralLike(node.arguments[0])
      ) {
        addImport(node.arguments[0].text, node.arguments[0].getStart(sf), false);
      }
    }

    // exported declarations
    if (ts.isVariableStatement(node)) {
      const mods = ts.getModifiers(node);
      const hasExport = mods?.some((m) => m.kind === ts.SyntaxKind.ExportKeyword) ?? false;
      if (hasExport) {
        for (const decl of node.declarationList.declarations) {
          const names: string[] = [];
          collectBindingNames(decl.name, names);
          names.forEach(addExport);
        }
      }
    } else if (ts.isExportAssignment(node)) {
      // handled above
    } else {
      const name = exportedName(node);
      if (name) addExport(name);
      const mods = ts.canHaveModifiers(node) ? ts.getModifiers(node) : undefined;
      if (mods?.some((m) => m.kind === ts.SyntaxKind.DefaultKeyword)) addExport("default");
    }

    // function complexities
    if (isFunctionLike(node) && !ts.isConstructorDeclaration(node)) {
      // skip overload signatures without a body
      if ((node as ts.FunctionLikeDeclaration).body) {
        let name = "";
        if ((ts.isFunctionDeclaration(node) || ts.isFunctionExpression(node)) && node.name) {
          name = node.name.text;
        } else if (ts.isMethodDeclaration(node) || ts.isGetAccessorDeclaration(node) || ts.isSetAccessorDeclaration(node)) {
          name = node.name ? node.name.getText(sf) : "<method>";
        } else if (ts.isArrowFunction(node)) {
          const p = node.parent;
          if (p && ts.isVariableDeclaration(p) && ts.isIdentifier(p.name)) name = p.name.text;
          else if (p && ts.isPropertyAssignment(p) && p.name) name = p.name.getText(sf);
        }
        if (!name) name = `<anonymous@${lineOf(sf, node.getStart(sf))}>`;
        const startLine = lineOf(sf, node.getStart(sf));
        const endLine = lineOf(sf, node.getEnd());
        functions.push({
          name,
          line: startLine,
          complexity: complexityOf(node),
          lines: Math.max(1, endLine - startLine + 1),
        });
      }
    }

    ts.forEachChild(node, visit);
  };

  visit(sf);
  return {
    imports,
    exports: [...new Set(exports)].sort(),
    functions,
  };
}

const NODE_BUILTINS = new Set([
  "assert",
  "async_hooks",
  "buffer",
  "child_process",
  "cluster",
  "console",
  "crypto",
  "dgram",
  "diagnostics_channel",
  "dns",
  "domain",
  "events",
  "fs",
  "http",
  "http2",
  "https",
  "inspector",
  "module",
  "net",
  "os",
  "path",
  "perf_hooks",
  "process",
  "punycode",
  "querystring",
  "readline",
  "repl",
  "stream",
  "string_decoder",
  "timers",
  "tls",
  "trace_events",
  "tty",
  "url",
  "util",
  "v8",
  "vm",
  "wasi",
  "worker_threads",
  "zlib",
]);

export function isNodeBuiltin(spec: string): boolean {
  if (spec.startsWith("node:")) return true;
  const first = spec.split("/")[0];
  return NODE_BUILTINS.has(first);
}

export function packageNameFor(spec: string): string {
  if (spec.startsWith("@")) {
    const parts = spec.split("/");
    return parts.length >= 2 ? `${parts[0]}/${parts[1]}` : spec;
  }
  return spec.split("/")[0];
}

function stripQuery(spec: string): string {
  return spec.split("?")[0].split("#")[0];
}

function makeRelativeCandidate(joined: string): string[] {
  const candidates = [joined];
  const ext = path.posix.extname(joined);
  if (ext === ".js") candidates.push(joined.slice(0, -3) + ".ts", joined.slice(0, -3) + ".tsx", joined.slice(0, -3) + ".jsx");
  if (ext === ".jsx") candidates.push(joined.slice(0, -4) + ".tsx");
  if (ext === ".mjs") candidates.push(joined.slice(0, -4) + ".mts");
  if (ext === ".cjs") candidates.push(joined.slice(0, -4) + ".cts");
  for (const e of [...SOURCE_EXTENSIONS, ".json"]) candidates.push(joined + e);
  for (const e of [...SOURCE_EXTENSIONS, ".json"]) candidates.push(`${joined}/index${e}`);
  return candidates;
}

export interface ResolveContext {
  root: string;
  filesSet: Set<string>;
  aliases: PathAlias[];
}

export interface ResolvedSpecifier {
  kind: ImportKind;
  resolved: string | null;
  packageName?: string;
}

function findInFiles(candidates: string[], filesSet: Set<string>): string | null {
  for (const c of candidates) {
    const normalized = path.posix.normalize(c);
    if (normalized.startsWith("../")) continue;
    if (filesSet.has(normalized)) return normalized;
  }
  return null;
}

function matchAlias(spec: string, alias: PathAlias): string | null {
  const p = alias.pattern;
  const star = p.indexOf("*");
  if (star === -1) return spec === p ? "" : null;
  const prefix = p.slice(0, star);
  const suffix = p.slice(star + 1);
  if (!spec.startsWith(prefix) || !spec.endsWith(suffix)) return null;
  if (spec.length < prefix.length + suffix.length) return null;
  return spec.slice(prefix.length, spec.length - suffix.length);
}

export function resolveSpecifier(fromFile: string, rawSpecifier: string, ctx: ResolveContext): ResolvedSpecifier {
  const spec = stripQuery(rawSpecifier);
  if (spec.startsWith(".")) {
    const joined = path.posix.join(path.posix.dirname(fromFile), spec);
    const resolved = findInFiles(makeRelativeCandidate(joined), ctx.filesSet);
    return resolved ? { kind: "internal", resolved } : { kind: "unresolved", resolved: null };
  }
  if (spec.startsWith("/")) {
    return { kind: "unresolved", resolved: null };
  }
  if (isNodeBuiltin(spec)) return { kind: "builtin", resolved: null };

  for (const alias of ctx.aliases) {
    const starValue = matchAlias(spec, alias);
    if (starValue === null) continue;
    for (const target of alias.targets) {
      const substituted = target.replace("*", starValue);
      const abs = path.resolve(alias.baseDir, substituted);
      const rel = path.relative(ctx.root, abs).replace(/\\/g, "/");
      if (rel.startsWith("..")) continue;
      const resolved = findInFiles(makeRelativeCandidate(rel), ctx.filesSet);
      if (resolved) return { kind: "internal", resolved };
    }
    return { kind: "unresolved", resolved: null };
  }

  return { kind: "package", resolved: null, packageName: packageNameFor(spec) };
}
