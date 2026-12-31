import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..");
const cliPath = path.join(repoRoot, "dist", "cli.js");
const demoRoot = path.join(repoRoot, "examples", "demo-repo");

function runCli(cwd: string, args: string[]) {
  return spawnSync(process.execPath, [cliPath, ...args], { cwd, encoding: "utf8" });
}

test("cli e2e: init → analyze → assess → gate (block) → prompt → baseline → gate (pass)", () => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "autoatlas-cli-"));
  try {
    fs.cpSync(demoRoot, tmp, { recursive: true });
    // start from a clean repo: only source + package.json/tsconfig, then let `atlas init` write the default policy
    fs.rmSync(path.join(tmp, ".autoatlas"), { recursive: true, force: true });

    let r = runCli(tmp, ["init"]);
    assert.equal(r.status, 0, r.stderr);
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "quality.yaml")));

    r = runCli(tmp, ["analyze"]);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /AutoAtlas Analyze/);
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "project.map.json")));
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "dependency.graph.json")));

    r = runCli(tmp, ["assess"]);
    assert.equal(r.status, 0, r.stderr);
    assert.match(r.stdout, /Verdict: BLOCKED/);
    const assessment = JSON.parse(fs.readFileSync(path.join(tmp, ".autoatlas", "assessment.json"), "utf8"));
    assert.equal(assessment.verdict, "BLOCKED");
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "passport.md")));

    r = runCli(tmp, ["gate", "--quiet"]);
    assert.equal(r.status, 1, "gate must block");

    r = runCli(tmp, [
      "prompt",
      "--goal",
      "Remove billing's dependency on auth internals via an AuthService interface",
      "--module",
      "billing",
      "--id",
      "T-e2e",
    ]);
    assert.equal(r.status, 0, r.stderr || r.stdout);
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "tasks", "T-e2e.yaml")));
    const promptText = fs.readFileSync(path.join(tmp, ".autoatlas", "prompts", "T-e2e.md"), "utf8");
    assert.ok(promptText.includes("## ROLE"));
    assert.ok(promptText.includes("src/billing/invoice.ts"));
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "prompts", "T-e2e.context.json")));

    r = runCli(tmp, ["baseline", "set"]);
    assert.equal(r.status, 0, r.stderr || r.stdout);
    assert.ok(fs.existsSync(path.join(tmp, ".autoatlas", "baseline.json")));

    r = runCli(tmp, ["gate"]);
    assert.equal(r.status, 0, r.stdout + r.stderr);
    assert.match(r.stdout, /PASS_WITH_ADVISORY/);

    r = runCli(tmp, ["gate", "--no-baseline", "--quiet"]);
    assert.equal(r.status, 1, "--no-baseline ignores the frozen baseline");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("cli e2e: unknown command exits 2", () => {
  const r = runCli(repoRoot, ["nope"]);
  assert.equal(r.status, 2);
});
