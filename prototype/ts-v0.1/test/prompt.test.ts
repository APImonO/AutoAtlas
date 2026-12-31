import test from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { analyzeRepo } from "../src/core/analyze.js";
import { loadConfig } from "../src/core/config.js";
import { generatePrompt } from "../src/core/prompt.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const demoRoot = path.resolve(here, "../examples/demo-repo");

function setup() {
  const config = loadConfig(demoRoot).config;
  const analysis = analyzeRepo(demoRoot, { config });
  return { config, analysis };
}

test("prompt: builds a scoped task card with required sections and dependency context", () => {
  const { config, analysis } = setup();
  const g = generatePrompt(analysis, config, {
    goal: "Remove billing's dependency on auth internals via AuthService.",
    modules: ["billing"],
    id: "T-test",
    createdAt: "2026-01-01T00:00:00.000Z",
  });

  assert.equal(g.id, "T-test");
  assert.deepEqual(g.scope, ["src/billing/complexity.ts", "src/billing/invoice.ts"]);
  for (const section of ["## ROLE", "## TASK", "## SCOPE", "## READ", "## INVARIANTS", "## DONE WHEN", "## FORBIDDEN", "## OUTPUT"]) {
    assert.ok(g.prompt.includes(section), `missing section ${section}`);
  }
  assert.ok(g.prompt.includes("src/billing/invoice.ts"));
  assert.ok(g.prompt.includes("src/auth/internal/session.ts"), "direct dependency should be included");
  assert.ok(g.prompt.includes("src/shared/result.ts"), "transitive context should be included");
  assert.ok(g.prompt.includes("src/billing/invoice.test.ts"), "test file should be included");
  assert.ok(g.prompt.includes("billing-no-auth-internal"), "boundary rule should become an invariant");
  assert.ok(g.prompt.includes("npm run typecheck"));
  assert.ok(g.prompt.includes("npm test"));
  assert.ok(g.prompt.includes("atlas gate ."));
  assert.ok(g.task.scope instanceof Array);
  assert.equal(g.included.find((c) => c.path === "src/billing/invoice.test.ts")!.role, "test");
  assert.ok(g.taskYaml.includes("task_id: T-test"));
});

test("prompt: --scope selects explicit files; maxContextChars bounds context and records omissions", () => {
  const { config, analysis } = setup();
  const g = generatePrompt(analysis, config, {
    goal: "Change order parsing",
    scopes: ["src/orders/**"],
    id: "T-scope",
  });
  assert.deepEqual(g.scope, ["src/orders/order.ts"]);

  const tight = generatePrompt(analysis, config, {
    goal: "Remove billing's dependency on auth internals via AuthService.",
    modules: ["billing"],
    id: "T-tight",
    maxContextChars: 1200,
  });
  const used = tight.included.reduce((n, c) => n + c.chars, 0);
  assert.ok(used <= 1200, `context should fit budget (used ${used})`);
  assert.ok(tight.included.some((c) => c.truncated) || tight.omitted.length > 0);
});

test("prompt: refuses to run without a goal or scope", () => {
  const { config, analysis } = setup();
  assert.throws(() => generatePrompt(analysis, config, { goal: "", modules: ["billing"] }), /goal/);
  assert.throws(() => generatePrompt(analysis, config, { goal: "do something" }), /module|scope/i);
  assert.throws(() => generatePrompt(analysis, config, { goal: "do something", modules: ["nope"] }), /not found/);
});
