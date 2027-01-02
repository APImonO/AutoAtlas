# English launch drafts

> Status: **drafts for manual posting**. Adapt to each community's self-promotion rules.

## Show HN

**Title:** Show HN: AutoAtlas – a trust layer that makes AI code changes prove themselves

**Body:**

Coding agents are good at writing a diff. The part I keep missing is a cheap way to answer: *what changed, what could it affect, and what evidence says this is safe to merge?*

AutoAtlas is my attempt at that layer. It is a language-agnostic codebase compiler written in Rust:

- `atlas audit .` — zero-config, one-screen verdict: blocking/advisory findings, cycles, boundary violations, unresolved imports, language count. Exit codes match a gate (0 pass, 1 BLOCKED/UNKNOWN, 2 error).
- `atlas badge . --out badge.svg` — deterministic shields-style SVG (verdict color + blocking count). It also accepts `atlas audit --json` via stdin/file.
- `atlas gate . --quiet` — CI-friendly. With `verification.strict: true`, a clean static scan without executed required commands is **UNKNOWN**, not a false PASS.
- `atlas rewrite . --agent-cmd "<your agent>"` — agent-agnostic loop: gate → fix prompt → run your agent → verify. Works in an isolated copy by default; `--in-place` snapshots and rolls back on failure. Trust Guard rejects runs where the agent tampers with policy/baseline/structure policy, goes out of SCOPE, or exceeds budgets. SARIF inputs are snapshotted before the agent runs.
- Atlas Studio — browser Studio via `atlas studio . --open` (bundled 5-file `ui/`, bilingual 中文/English, three-step C-panel approval: review → save & apply → approve & run); optional Tauri desktop shell. Includes a structure canvas, prompts, a file editor with hash-based 409 conflicts, backups/history/restore, and an execute-rewrite dialog.

It currently has 7 language adapters (TypeScript/JavaScript, Python, Java/Kotlin, C/C++, Go, Rust, C#), 291 local tests on Windows (290 on the Linux CI runner), MCP stdio tools, an `atlas link` command for AGENTS.md/CLAUDE.md/Cursor rules, and an AI-PR Guardian workflow example.

**What is NOT proven yet (be skeptical):**
- No built-in LLM. The rewrite loop was tested with a Node fake agent, not a real Claude Code/Codex session.
- The repo's own `.github/workflows/ci.yml` is green across all three jobs on GitHub-hosted runners (run 53312817758, commit ff2f09b): `build-test` on `ubuntu-latest` (1m39s; 290 passed, 27 suites), `windows-smoke` on `windows-latest` (3m26s; 291 passed, 27 suites + demo analyze/assess/gate contract), and `docs-check` (6s; PASS 5/5). The AI-PR Guardian workflow and the `action.yml` consumer action are checked locally as YAML/step simulation only — not run on a GitHub-hosted runner; the macOS runner, fork PRs and SARIF upload/code scanning are also untested.
- MCP was tested over raw stdio, not in a real MCP client.
- Windows x64 preview only; unsigned; no MSI/NSIS. A PowerShell installer provides Lite (~3.5 MB, CLI + browser Studio, no WebView2) or Full (~19.4 MB, with desktop shell); optional `-AutoUpdate` registers a daily task (off by default). Apache-2.0.
- It is a static + command-gate layer, not a sandbox or a replacement for SAST.

**Try it:** Windows preview (CLI + Studio zips with SHA-256): https://github.com/APImonO/AutoAtlas-releases/releases
Source and docs: https://github.com/APImonO/AutoAtlas

I'd like feedback from people who actually run coding agents on multi-language repos: what would make a gate like this trustworthy enough to keep in CI? And what is the most annoying false positive you hit?


## Reddit (short version — r/rust / r/programming; check each sub's rules first)

**Title (r/rust):** I built a Rust-based trust layer/gate for AI-generated code changes (language-agnostic, 291 local tests)

I wanted a fast answer to “can I trust this diff from a coding agent?” without wiring together five tools.

AutoAtlas compiles a repo into an import graph + quality passport; `atlas audit .` gives a compact verdict and `atlas gate` is CI-friendly. The part I think is different: `atlas rewrite` wraps an external coding agent (no bundled LLM) and re-verifies. With `verification.strict: true`, missing required command evidence makes a clean static scan UNKNOWN instead of PASS. Trust Guard rejects policy/baseline tampering, out-of-scope edits and budget overruns; SARIF inputs are snapshotted so the agent cannot edit the report to weaken the gate.

There are also Studio (browser via `atlas studio . --open`; optional Tauri desktop), 10 MCP tools, `atlas link`, and an AI-PR Guardian workflow example.

Honest limits: 291 local tests on Windows (290 on the Linux CI runner), no real third-party benchmark; fake agent only (no real Claude/Codex E2E); the repo's three-job CI is green on GitHub-hosted ubuntu + windows, but the consumer action, AI-PR Guardian, macOS runner, fork PRs and SARIF upload/code scanning are not hosted-runner tested; MCP not tested in a real client; Windows preview, unsigned; Apache-2.0.

Source: https://github.com/APImonO/AutoAtlas
Windows preview: https://github.com/APImonO/AutoAtlas-releases/releases

Happy to answer implementation questions (Rust core, plan hash/archives, Trust Guard, Tauri server).
