import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { analyzeRepo } from "../src/core/analyze.js";
import { loadConfig } from "../src/core/config.js";
import { assessRepo } from "../src/core/assess.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const demoRoot = path.resolve(here, "../examples/demo-repo");

function run() {
  const config = loadConfig(demoRoot).config;
  const analysis = analyzeRepo(demoRoot, { config, generatedAt: "2026-01-01T00:00:00.000Z" });
  return assessRepo(demoRoot, analysis, config, { baseline: null, generatedAt: "2026-01-01T00:00:01.000Z" });
}

test("assess: demo repo is BLOCKED with three blocking findings and two advisories", () => {
  const a = run();
  assert.equal(a.verdict, "BLOCKED");
  assert.equal(a.blockingCount, 3);
  assert.equal(a.advisoryCount, 2);
  assert.deepEqual(
    a.findings.filter((f) => f.blocking).map((f) => f.ruleId).sort(),
    ["boundary", "cycles", "undeclaredDependency"],
  );
  assert.ok(a.findings.some((f) => f.ruleId === "largeFile" && !f.blocking));
  assert.ok(a.findings.some((f) => f.ruleId === "highComplexity" && !f.blocking));
  assert.equal(a.metrics.cycles, 1);
  assert.equal(a.metrics.boundaryViolations, 1);
  assert.equal(a.metrics.undeclaredPackages, 1);
  assert.equal(a.metrics.secretSuspicions, 0);
  assert.ok(a.gates.find((g) => g.id === "cycles")!.status === "fail");
  assert.ok(a.unknowns.some((u) => u.includes("not executed")));
  assert.equal(a.provenance.tool, "autoatlas");
});

test("assess: baseline turns every current finding into existing / non-blocking", () => {
  const fresh = run();
  const baseline = new Set(fresh.findings.map((f) => f.fingerprint));
  const config = loadConfig(demoRoot).config;
  const analysis = analyzeRepo(demoRoot, { config });
  const a = assessRepo(demoRoot, analysis, config, { baseline });
  assert.equal(a.verdict, "PASS_WITH_ADVISORY");
  assert.equal(a.blockingCount, 0);
  assert.ok(a.findings.every((f) => f.freshness === "existing"));
  assert.equal(a.totals.existingFindings, fresh.findings.length);
  assert.equal(a.provenance.baselineUsed, true);
});

test("assess: verdict and fingerprints are deterministic for the same inputs", () => {
  const a = run();
  const b = run();
  assert.equal(a.verdict, b.verdict);
  assert.deepEqual(a.findings.map((f) => f.fingerprint), b.findings.map((f) => f.fingerprint));
  assert.deepEqual(a.metrics, b.metrics);
});

test("assess: detects a hard-coded secret without echoing its value", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "autoatlas-secret-"));
  try {
    fs.mkdirSync(path.join(tmp, "src"), { recursive: true });
    fs.writeFileSync(path.join(tmp, "package.json"), JSON.stringify({ name: "tmp", dependencies: {} }), "utf8");
    fs.writeFileSync(
      path.join(tmp, "src", "leak.ts"),
      'export const key = "AKIAABCDEFGHIJKLMNOP";\n',
      "utf8",
    );
    const config = loadConfig(tmp).config;
    const analysis = analyzeRepo(tmp, { config });
    const a = assessRepo(tmp, analysis, config, { baseline: null });
    const secret = a.findings.find((f) => f.ruleId === "secret");
    assert.ok(secret, "secret finding should exist");
    assert.equal(secret!.blocking, true);
    assert.ok(!JSON.stringify(a).includes("AKIAABCDEFGHIJKLMNOP"), "secret value must be withheld");
    assert.equal(a.verdict, "BLOCKED");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("assess: empty repo is UNKNOWN, not PASS", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "autoatlas-empty-"));
  try {
    fs.writeFileSync(path.join(tmp, "package.json"), JSON.stringify({ name: "empty" }), "utf8");
    const config = loadConfig(tmp).config;
    const analysis = analyzeRepo(tmp, { config });
    const a = assessRepo(tmp, analysis, config, { baseline: null });
    assert.equal(a.verdict, "UNKNOWN");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
