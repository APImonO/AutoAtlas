import type { FileInfo } from "../types.js";

export interface FileCycle {
  /** sorted list of files in the strongly connected component */
  files: string[];
  /** sorted unique module ids containing those files */
  modules: string[];
}

/**
 * Find circular dependencies at file granularity using Tarjan's SCC algorithm.
 * A single file counts as a cycle only when it imports itself.
 */
export function findFileCycles(files: FileInfo[]): FileCycle[] {
  const adjacency = new Map<string, string[]>();
  for (const f of files) {
    const targets = new Set<string>();
    for (const imp of f.imports) {
      if (imp.kind === "internal" && imp.resolved) targets.add(imp.resolved);
    }
    adjacency.set(f.path, [...targets].sort());
  }

  let index = 0;
  const indices = new Map<string, number>();
  const lowlink = new Map<string, number>();
  const stack: string[] = [];
  const onStack = new Set<string>();
  const components: string[][] = [];

  const strongConnect = (v: string): void => {
    indices.set(v, index);
    lowlink.set(v, index);
    index += 1;
    stack.push(v);
    onStack.add(v);

    for (const w of adjacency.get(v) ?? []) {
      if (!indices.has(w)) {
        strongConnect(w);
        lowlink.set(v, Math.min(lowlink.get(v)!, lowlink.get(w)!));
      } else if (onStack.has(w)) {
        lowlink.set(v, Math.min(lowlink.get(v)!, indices.get(w)!));
      }
    }

    if (lowlink.get(v) === indices.get(v)) {
      const comp: string[] = [];
      let w: string | undefined;
      do {
        w = stack.pop();
        if (w === undefined) break;
        onStack.delete(w);
        comp.push(w);
      } while (w !== v);
      components.push(comp.sort());
    }
  };

  const nodes = [...adjacency.keys()].sort();
  for (const v of nodes) {
    if (!indices.has(v)) strongConnect(v);
  }

  const fileById = new Map(files.map((f) => [f.path, f]));
  const cycles: FileCycle[] = [];
  for (const comp of components) {
    const isCycle = comp.length > 1 || (comp.length === 1 && (adjacency.get(comp[0]) ?? []).includes(comp[0]));
    if (!isCycle) continue;
    const modules = [...new Set(comp.map((p) => fileById.get(p)?.moduleId ?? p))].sort();
    cycles.push({ files: [...comp].sort(), modules });
  }
  cycles.sort((a, b) => a.files[0].localeCompare(b.files[0]));
  return cycles;
}

/** All nodes that can reach `targetId`, following dependency edges backwards. */
export function reverseReachable(edges: { from: string; to: string }[], targetId: string): Set<string> {
  const reverse = new Map<string, string[]>();
  for (const e of edges) {
    if (!reverse.has(e.to)) reverse.set(e.to, []);
    reverse.get(e.to)!.push(e.from);
  }
  const seen = new Set<string>();
  const queue = [targetId];
  while (queue.length > 0) {
    const cur = queue.shift()!;
    for (const p of reverse.get(cur) ?? []) {
      if (seen.has(p)) continue;
      seen.add(p);
      queue.push(p);
    }
  }
  return seen;
}
