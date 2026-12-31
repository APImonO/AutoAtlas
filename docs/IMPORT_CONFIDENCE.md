# Import confidence (T1-1, plan v2.0 §4)

Regex import extraction used to treat anything that looked like an import as fact: a commented-out
`import x from './old'` or a `require('./example')` inside a documentation string could create fake
dependencies, fake cycles, fake boundaries and — worst — a blocking `unresolvedImport` finding.
This feature adds a **confidence tier** to every extracted import and a **shared lexical mask** so
adapters can tell executable code from comments and string literals.

It is still static, regex/lexer-level analysis — **not tree-sitter, not an LSP, not a compiler**.
The goal is to reduce false blockers and false edges without changing any existing default for
real imports.

## 1. Confidence tiers

`src/model.rs`:

```rust
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportConfidence { High, Medium, Low }

impl Default for ImportConfidence { fn default() -> Self { Self::High } }
```

| Tier | Meaning | Emitted today |
|---|---|---|
| `High` | The import hit starts in executable code: static import/export syntax, `#include`, Java/Kotlin `import`, Python `import`/`from`, Go/Rust/C# code tokens. | All static import forms, and every import from the hand-written lexer adapters |
| `Medium` | A syntax-allowed dynamic form whose specifier is a string argument: TypeScript/JavaScript `require("...")` and `import("...")`. The call itself starts in code. | `typescript.rs` `require_re` / `dynamic_import_re` |
| `Low` | Reserved for mask-zone / heuristic hits. No built-in adapter emits it today. | none (gate tiering already treats it like `Medium`) |

`ImportRef` gains one additive field:

```rust
#[serde(default)]
pub confidence: ImportConfidence,
```

* Serialized in every `ImportRef` as `"confidence": "high" | "medium" | "low"`, next to the
  unchanged `specifier`, `line`, `kind`, `resolved`, `package`, `language` fields.
* Old `project.map.json` / `assessment.json` entries without the field deserialize as `High`
  (the pre-confidence behaviour). No schema version bump; no existing field was renamed or removed.
* Every adapter sets confidence on its `RawImport`; `src/analyze.rs` copies it into `ImportRef`.

## 2. Shared lexical mask — `src/adapters/mask.rs`

No new dependency. The scanner is byte-oriented so every offset stays a source-byte offset.

```rust
pub enum LangMask { TsJs, Python, C, Cpp, Java, Kotlin, Go, CSharp, Rust }
impl LangMask {
    pub fn for_extension(ext: &str) -> Option<Self>;
    pub fn for_path(path: &str) -> Option<Self>;
}

pub const ZONE_CODE: u8 = 0;
pub const ZONE_STRING: u8 = 1;
pub const ZONE_COMMENT: u8 = 2;

/// One byte per source byte: ZONE_CODE / ZONE_STRING / ZONE_COMMENT.
pub fn zone_mask(lang: LangMask, text: &str) -> Vec<u8>;

/// Same-length copy of `text`: every non-code byte becomes an ASCII space,
/// newline bytes (`\n`, `\r`) and all code bytes are preserved verbatim.
pub fn code_mask(lang: LangMask, text: &str) -> Vec<u8>;

pub fn zone_at(zones: &[u8], offset: usize) -> u8; // out-of-range => ZONE_CODE
```

Invariants (locked by unit tests in `mask.rs`):

* `zone_mask(...).len() == text.len()` and `code_mask(...).len() == text.len()`.
* `code_mask` keeps every newline byte and every code byte at its original offset, so line numbers
  and byte offsets are 1:1 with the source.
* Comments and string/char literals — **including their delimiters** — are replaced by spaces in
  `code_mask`. A code regex can therefore run over `code_mask` without matching fake text; but
  adapters do not do that: they run the original regex over the original text and use the mask
  only to classify the **start offset** of the hit (see below).
* Unterminated comments/strings never panic. Block comments and multi-line/triple/raw literals run
  to the end of input; single-line literals stop before an unescaped newline so following lines
  can still be scanned.
* Non-ASCII text is handled byte-wise; whole literal/comment spans are blanked byte-for-byte, so
  `code_mask` stays valid UTF-8 and byte lengths are preserved.

### Why start-offset classification does not drop real imports

A real static import has its *specifier* inside a string literal — that literal is masked by
`code_mask` — but the regex match (and the adapter's zone check) starts at the `import` / `export`
/ `#include` / `using` keyword or at the line start, which is **code**. Example:

```ts
import x from "./real";   // mask at 'import' = ZONE_CODE  -> High (kept)
```

Whereas:

```ts
/* import x from "./ghost"; */   // line-start zone = ZONE_COMMENT -> dropped
const s = "require('./ghost')";  // 'require' zone = ZONE_STRING   -> dropped
```

### Per-language scanner rules

| `LangMask` | Comments | Strings / literals |
|---|---|---|
| `TsJs` | `//`, `/* */` | `'...'`, `"..."` with backslash escapes; template literals with one level of `${ ... }` expression scanning (interpolation bodies are code again; nested templates/strings/comments inside them are scanned recursively; braces counted). |
| `Python` | `# ...` | `'...'`, `"..."` (backslash escapes, single-line recovery at newline), `'''...'''`, `"""..."""` including multi-line docstrings. |
| `C`, `Cpp`, `Java`, `Kotlin` | `//`, `/* */` (non-nested) | `'...'`, `"..."` with backslash escapes and backslash-newline continuation; single-line literals stop before an unescaped newline. |
| `Go` | `//`, `/* */` | `"..."`, `'...'` (escapes), backtick raw strings (multi-line, no escapes). |
| `CSharp` | `//`, `/* */` | `'...'`, `"..."` (escapes), interpolated `$"..."`, verbatim `@"..."` (doubled `""`), `$@"..."` / `@$"..."`, raw `"""..."""` (3+ quote delimiter, supports longer quote runs). |
| `Rust` | `//`, **nested** `/* */` | `"..."`, byte `b"..."` / C `c"..."` strings, raw `r"..."` / `r#"..."#` / `br#"..."#`, char literals `'a'`, `'\n'`, `'\u{...}'`; lifetimes (`'a`, `'static`) stay code. |

## 3. Adapter classification

All adapters were updated; each keeps its previous extraction syntax and resolution logic.

| Adapter | Mask | Rule | Resulting confidence |
|---|---|---|---|
| `typescript.rs` (`.ts/.tsx/.mts/.cts/.js/.jsx/.mjs/.cjs`) | `TsJs` | `imports_re`, `export_from_re`: keep only if match start is `ZONE_CODE` | `High` |
| | | `require_re`, `dynamic_import_re`: keep only if match start is `ZONE_CODE` (the call is code; its string argument is allowed by syntax) | `Medium` |
| | | any hit whose start is `ZONE_COMMENT` or `ZONE_STRING` (incl. template text) | dropped |
| `python.rs` (`.py/.pyi`) | `Python` | per-line regex as before, but a line is considered only when its first byte is `ZONE_CODE` | `High` |
| `jvm.rs` (`.java/.kt/.kts`) | `Java` / `Kotlin` | `import_re` match (`^\s*import ...`) must start in `ZONE_CODE` | `High` |
| `clike.rs` (C/C++ headers/sources) | `C` / `Cpp` | `include_re` match (`^\s*#\s*include ...`) must start in `ZONE_CODE` | `High` |
| `go.rs` (`.go`) | (lexer; mask covered by tests) | hand-written Go lexer/import parser already ignores comments and string/rune/raw literals; such text never reaches the `import` parser | `High` |
| `rustlang.rs` (`.rs`) | (lexer) | hand-written Rust lexer skips comments, strings/raw strings/chars, lifetimes; only `use` trees and external `mod x;` are emitted | `High` |
| `csharp.rs` (`.cs`) | (lexer) | hand-written C# lexer skips comments, normal/verbatim/interpolated/raw strings, chars; only using directives are emitted | `High` |

TypeScript deduplication (same line + specifier from multiple regexes) now keeps the
highest-confidence hit first, then restores the original `(line, specifier)` order.

**Why Go / Rust / C# are still `High` only:** their adapters were already token/lexer based and
therefore never produced imports from comments or string contents (fake imports in comments/raw
strings/verbatim strings are dropped by the lexers). The shared masker still supports those
languages and has reverse tests; there is no dynamic-import syntax to mark `Medium`.

Comments and string-literal contents never produce an `ImportRef` anymore for the regex adapters,
so they also disappear from `metrics.unresolvedImports`, graph edges, cycles and boundaries.

## 4. Gate / assess policy

`Config.gates` gains one opt-in, defaulted key (old YAML without it keeps working):

```yaml
gates:
  unresolvedImport: block          # legacy key, unchanged default
  unresolvedImportConfidence: warn # block | warn | off  (default warn)
```

* `High` confidence `Unresolved` imports follow `gates.unresolvedImport` exactly as before
  (default `block`): same message, severity `high`, evidence, fingerprint and rule id.
* `Medium` / `Low` confidence `Unresolved` imports follow `gates.unresolvedImportConfidence`:
  * `warn` (default) → advisory finding, **never blocks**. Severity is downgraded
    (`medium` for `Medium`, `low` for `Low`).
  * `block` → blocking finding, like the legacy rule.
  * `off` → no finding is emitted for these tiers at all.
* Both tiers keep `ruleId: "unresolvedImport"`; both keep
  `fingerprint: "unresolved:<file>:<specifier>"`, so existing baselines still match if a hit's tier
  changes. The classic six-gate table and its order are unchanged.
* `evidence` for `Medium`/`Low` keeps the old `"<file>:<line> imports <specifier>"` prefix and
  appends `" | confidence=<medium|low>"`. `High` evidence is byte-for-byte the old string.
* `severity`: High → `high`, Medium → `medium`, Low → `low`.
* `metrics.unresolvedImports` remains the raw count of extracted `Unresolved` imports of **any**
  confidence and regardless of gate mode (`off` included), consistent with how the legacy gate
  already counted imports even when its finding was suppressed. It is a fact counter, not a
  blocking counter. `audit`'s `unresolvedImports` therefore still shows the raw count; verdicts
  and blocking/advisory counts come from findings.
* `GateSummary` for `unresolvedImport`: `mode` reports the strictest configured unresolved rule
  (`off` if `unresolvedImport: off`; otherwise `block` if either key says `block`; otherwise the
  legacy value). `status` is derived from the actual findings (`fail` if any blocking,
  `warn` if only advisory, `pass` if none, `off` if disabled).
* Baseline: existing logic applies to every tier — a finding whose fingerprint is in the baseline
  is `existing` and non-blocking, even under `block` policy.

### Precedence table

| `unresolvedImport` | `unresolvedImportConfidence` | High unresolved | Medium / Low unresolved |
|---|---|---|---|
| `block` (default) | `warn` (default) | block | **advisory** |
| `block` | `block` | block | block |
| `block` | `off` | block | no finding |
| `warn` | `warn` | advisory | advisory |
| `warn` | `block` | advisory | block |
| `warn` | `off` | advisory | no finding |
| `off` | any | no finding | no finding (`unresolvedImport: off` is the master switch) |
| any unknown value | — | behaves like `warn`/legacy as before | `warn`-like advisory unless `off`/`block` |

`config_template()` documents and includes `unresolvedImportConfidence: warn`; `Config::gate_mode`
also accepts `"unresolvedImportConfidence"`.

### What does not change

* No CLI command, flag, exit-code rule, directory layout, MCP tool name, or existing JSON key.
* `audit --json` keeps its compact schema (raw `unresolvedImports` count included).
* Gate defaults (`cycles=block boundary=block unresolvedImport=block secret=block largeFile=warn
  moduleWithoutTests=off`) and all other gates.
* Internal / package / builtin / system imports keep their existing resolution and graph edges;
  confidence is carried on them but only `Unresolved` findings are tiered. A `Medium` internal
  `require("../lib/real")` still contributes its graph edge.
* `examples/polyglot-demo` has no comment/string fake imports and no unresolved imports, so its
  audit numbers are unchanged: `BLOCKED`, exit 1, blocking 8, advisory 1, cycles 4, boundary 4,
  unresolved 0, languages 4.

## 5. Compatibility examples

```jsonc
// old project.map.json entry (still accepted) -> confidence = High
{ "specifier": "./missing", "line": 1, "kind": "unresolved", "language": "typescript" }

// new serialization
{ "specifier": "./missing", "line": 1, "kind": "unresolved", "language": "typescript", "confidence": "high" }
```

Old `.autoatlas/quality.yaml` without `gates.unresolvedImportConfidence` loads with `warn`; the
legacy `unresolvedImport: block` still blocks High-confidence unresolved imports.

## 6. Tests

* `src/adapters/mask.rs` `#[cfg(test)] mod tests` — 28 unit tests: for each language family
  (TS/JS, Python, C, C++, Java, Kotlin, Go, C#, Rust) line comments, block comments, strings/raw
  strings, fake imports inside comments/strings, real import starts staying code, escaped quotes,
  template interpolation, Rust nested comments/lifetimes, C# verbatim/raw strings, Unicode
  offsets, and unterminated input safety.
* `tests/import_confidence.rs` — 17 integration tests: legacy JSON defaulting to High and
  confidence round-trip; config defaults/template/old YAML; TypeScript High static vs Medium
  dynamic + fake text dropped; dynamic internal still Medium with graph edges; Python docstrings;
  Java/Kotlin/C++ block-comment fakes; Go/Rust/C# lexer adapters; comment/string-only fake imports
  producing no dependency/metric/finding; Medium default advisory; High default block with legacy
  evidence; `warn` / `block` / `off`; High blocking under every confidence policy;
  `unresolvedImport: off` master switch; Low tiering; CLI `audit` / `gate` exit codes and
  counters.
* Existing 181 tests (including `tests/adapters_extra.rs`, `tests/tsconfig_alias.rs`,
  `tests/audit.rs`, `tests/gate_truth.rs`, pipeline/quality/rewrite/studio) remain green.

## 7. Known limitations (not a parser)

* **No tree-sitter / LSP / compiler name resolution.** Masking is lexical and approximate; it does
  not evaluate syntax validity, type information, macros, conditional compilation or generated code.
* **TS/JS regex literals and JSX text are not parsed.** A regex literal containing a quote (e.g.
  `/["']/`) can be mistaken for the start of a string, and an apostrophe in JSX text (`don't`) can
  be mistaken for a string opener; this can mask code after it (conservative: a real import in
  that region could be missed). Ordinary code, strings, templates and comments are covered.
* **Template literal `${ ... }` expressions** are scanned one level deep as code; nested template
  literals inside them are handled recursively, but arbitrary regex literals inside interpolations
  inherit the regex-literal limitation. Text outside `${}` is masked as string.
* **Python f-strings** are treated as whole string literals (expressions inside `{...}` are not
  scanned as code). Python 3.12 same-quote nesting inside f-strings is approximated by the plain
  quote scanner. Only line-start statements are imported (same as before).
* **Java/Kotlin text blocks** (`"""..."""`) and **C++ raw strings** (`R"delim(...)delim"`) are not
  special-cased; they fall back to the plain quote rules. Kotlin raw strings are not masked as a
  single multi-line literal. Comments containing such literals could still leak/mask text.
* **C# interpolated string holes** (`$"{...}"`) are treated as part of the literal; verbatim
  `@"..."` with doubled quotes and raw `"""..."""` strings are supported. Preprocessor branches
  (`#if false`) are not evaluated.
* **Rust lifetimes** are kept as code (not strings). `#[path = "..."] mod` overrides and
  `include!`-generated modules remain outside the adapter's file mapping (pre-existing).
* Only the **match start** is checked against the mask; a match that starts in code but is
  syntactically broken by a literal boundary is not further validated. This is intentional: for a
  static import the specifier must sit inside a string literal, so the hit start — not the
  captured path — is the code indicator.
* **`Low` is never emitted by built-in adapters today**; it exists for future mask/fallback modes
  and is already handled by gate tiering. `Medium` hits still appear in `metrics` and internal
  graph edges; only `Unresolved` findings are confidence-tiered.
* Conservative fallback (per plan): if a masker bug ever drops real imports, switch the affected
  adapter to "mark only, never drop" (keep the hit with a lower confidence) instead of changing
  defaults. The mask tests pin the currently covered constructs.
* Config values other than `block` / `off` are treated as `warn` (same lenient style as other
  gate keys).
