import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { execFileSync } from "node:child_process";
import picomatch from "picomatch";

export const POSIX_SEP = "/";

export function toPosix(p: string): string {
  return p.replace(/\\/g, "/");
}

export function relPosix(root: string, abs: string): string {
  return toPosix(path.relative(root, abs)) || ".";
}

export function sha1(text: string): string {
  return crypto.createHash("sha1").update(text).digest("hex");
}

export function shortHash(text: string, n = 8): string {
  return sha1(text).slice(0, n);
}

export function countLines(text: string): number {
  if (text.length === 0) return 0;
  return text.split(/\r?\n/).length;
}

export function readTextIfExists(file: string): string | null {
  try {
    return fs.readFileSync(file, "utf8");
  } catch {
    return null;
  }
}

export function readJsonIfExists<T = unknown>(file: string): T | null {
  const text = readTextIfExists(file);
  if (text == null) return null;
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

export const DEFAULT_EXCLUDES = [
  "node_modules/**",
  ".git/**",
  "dist/**",
  "build/**",
  "coverage/**",
  ".autoatlas/**",
  ".next/**",
  ".nuxt/**",
  ".turbo/**",
  ".cache/**",
  "vendor/**",
  "**/*.min.js",
];

export type WalkResult = {
  files: string[];
  excludedDirs: string[];
};

/**
 * Recursively list files (repo-relative POSIX paths) without following symlinks.
 * Exclude patterns are picomatch globs over repo-relative POSIX paths.
 */
export function walkFiles(root: string, excludes: string[] = []): WalkResult {
  const patterns = [...new Set([...DEFAULT_EXCLUDES, ...excludes])];
  const isExcluded = picomatch(patterns, { dot: true });
  const files: string[] = [];
  const excludedDirs: string[] = [];

  const visit = (absDir: string, relDir: string) => {
    let entries: fs.Dirent[];
    try {
      entries = fs.readdirSync(absDir, { withFileTypes: true });
    } catch {
      return;
    }
    entries.sort((a, b) => a.name.localeCompare(b.name));
    for (const entry of entries) {
      const rel = relDir ? `${relDir}/${entry.name}` : entry.name;
      const abs = path.join(absDir, entry.name);
      if (entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) {
        if (isExcluded(rel) || isExcluded(`${rel}/`)) {
          excludedDirs.push(rel);
          continue;
        }
        visit(abs, rel);
      } else if (entry.isFile()) {
        if (isExcluded(rel)) continue;
        files.push(rel);
      }
    }
  };

  visit(root, "");
  return { files: files.sort(), excludedDirs };
}

export const SOURCE_EXTENSIONS = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] as const;

export function languageFor(file: string): string {
  const ext = path.posix.extname(file).toLowerCase();
  if (ext === ".ts" || ext === ".mts" || ext === ".cts") return "ts";
  if (ext === ".tsx") return "tsx";
  if (ext === ".js" || ext === ".mjs" || ext === ".cjs") return "js";
  if (ext === ".jsx") return "jsx";
  if (ext === ".json") return "json";
  if (ext === ".yaml" || ext === ".yml") return "yaml";
  if (ext === ".md") return "md";
  return "other";
}

export function isSourceFile(file: string): boolean {
  return (SOURCE_EXTENSIONS as readonly string[]).includes(path.posix.extname(file).toLowerCase());
}

export function isTestPath(file: string): boolean {
  return (
    /(^|\/)(__tests__|tests?)\//.test(file) ||
    /\.(test|spec)\.[^/]+$/i.test(file)
  );
}

export function isEntryName(file: string): boolean {
  const base = path.posix.basename(file).replace(/\.[^.]+$/, "").toLowerCase();
  return ["index", "main", "app", "server", "cli", "entry"].includes(base);
}

/** Owner module id for a source file: its containing directory. */
export function moduleIdForPath(file: string): string {
  const dir = path.posix.dirname(file);
  return `mod:${dir === "" ? "." : dir}`;
}

export function modulePathForId(id: string): string {
  return id.startsWith("mod:") ? id.slice(4) : id;
}

export function moduleDisplayName(modulePath: string): string {
  if (modulePath === "." || modulePath === "") return "(root)";
  return modulePath.split("/").pop() || modulePath;
}

export function writeFileEnsured(file: string, content: string): void {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content, "utf8");
}

export function todayIso(): string {
  return new Date().toISOString();
}

export function getCommit(root: string): string | null {
  try {
    const out = execFileSync("git", ["rev-parse", "HEAD"], {
      cwd: root,
      stdio: ["ignore", "pipe", "ignore"],
      encoding: "utf8",
    });
    return String(out).trim() || null;
  } catch {
    return null;
  }
}

export function truncateLines(text: string, maxChars: number): { text: string; truncated: boolean } {
  if (text.length <= maxChars) return { text, truncated: false };
  const cut = text.slice(0, Math.max(0, maxChars));
  const lastNl = cut.lastIndexOf("\n");
  return { text: lastNl > 0 ? cut.slice(0, lastNl) : cut, truncated: true };
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
