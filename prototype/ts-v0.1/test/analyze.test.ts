import test from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { analyzeRepo } from "../src/core/analyze.js";
import { loadConfig } from "../src/core/config.js";

const here = path.dirname(fileURLToPath(import.meta.url));
export const demoRoot = path.resolve(here, "../examples/demo-repo");

test("analyze: builds modules, resolves relative + tsconfig alias imports, aggregates edges", () => {
  const config = loadConfig(demoRoot).config;
  const result = analyzeRepo(demoRoot, { config, generatedAt: "2026-01-01T00:00:00.000Z" });
  const pm = result.projectMap;

  assert.equal(pm.repoName, "demo-saas");
  assert.equal(pm.schemaVersion, "0.1");
  assert.ok(pm.stats.sourceFiles >= 10);
  assert.ok(pm.modules.some((m) => m.path === "src/billing"));
  assert.ok(pm.modules.some((m) => m.path === "src/orders"));

  const invoice = pm.files.find((f) => f.path === "src/billing/invoice.ts");
  assert.ok(invoice, "invoice.ts should be scanned");
  assert.ok(
    invoice!.imports.some((i) => i.kind === "internal" && i.resolved === "src/auth/internal/session.ts"),
    "relative import should resolve to auth internal session",
  );

  const order = pm.files.find((f) => f.path === "src/orders/order.ts");
  assert.ok(order, "order.ts should be scanned");
  assert.ok(
    order!.imports.some((i) => i.kind === "internal" && i.resolved === "src/shared/result.ts"),
    "tsconfig @/* alias should resolve to src/shared/result.ts",
  );
  assert.ok(order!.imports.some((i) => i.kind === "package" && i.packageName === "zod"));

  assert.ok(pm.resolution.tsconfigPathAliases, "tsconfig paths should be loaded");
  assert.equal(pm.resolution.unresolvedInternalImports, 0);

  assert.ok(
    result.graph.edges.some(
      (e) => e.from === "mod:src/orders" && e.to === "pkg:zod" && e.type === "depends_on",
    ),
  );
  assert.ok(
    result.graph.edges.some(
      (e) => e.from === "mod:src/billing" && e.to === "mod:src/auth/internal" && e.type === "imports",
    ),
  );
  assert.ok(
    result.graph.edges.some((e) => e.from === "mod:src/billing" && e.to === "mod:src/orders"),
  );
  assert.ok(result.graph.nodes.some((n) => n.id === "pkg:zod" && n.type === "package"));
  assert.ok(pm.modules.find((m) => m.path === "src/billing")!.fanIn >= 1);
  assert.ok(result.graph.coverage.code && result.graph.coverage.package);
  assert.equal(result.graph.coverage.service, false, "service layer is explicitly not covered in v0.1");
});
