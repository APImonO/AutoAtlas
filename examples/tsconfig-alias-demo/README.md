# tsconfig alias demo

A tiny fixture that shows `compilerOptions.baseUrl` / `path` alias resolution in
the TypeScript adapter. Run `cargo run -- analyze examples/tsconfig-alias-demo`
(or point `atlas analyze` at this directory) and inspect `.autoatlas/project.map.json`.

## Expected resolution

| importing file | specifier | result |
| --- | --- | --- |
| `src/main.ts` | `billing/total` | `Internal` -> `src/billing/total.ts` (root `baseUrl: "src"`) |
| `src/main.ts` | `@shared/utils/format` | `Internal` -> `shared/utils/format.ts` (`paths`, `../shared/*` anchored at `baseUrl`) |
| `src/main.ts` | `@/cart` | `Internal` -> `src/cart.ts` (`paths: "@/*": ["*"]`) |
| `src/billing/total.ts` | `@shared/utils/format` | `Internal` -> `shared/utils/format.ts` |
| `apps/web/features/home.ts` | `@/cart` | `Internal` -> `apps/web/features/cart.ts` (nearest `apps/web/tsconfig.json` shadows the root config) |
| `apps/web/features/home.ts` | `shared/format` | `Internal` -> `apps/web/shared/format.ts` (nested `baseUrl: "."`) |

## Supported subset

* nearest `tsconfig.json` / `jsconfig.json` walking up from the importing file to
  the repository root (`tsconfig.json` wins in the same directory);
* JSONC line/block comments and trailing commas;
* `compilerOptions.baseUrl` and `compilerOptions.paths` with exact patterns or a
  single `*` per pattern; substitution candidates are tried in order;
* extension omission (`.ts .tsx .mts .cts .js .jsx .mjs .cjs .json`) and `index.*`,
  plus the `.js` -> `.ts/.tsx/.mts/.cts` specifier mapping used by relative imports;
* a matched `paths` pattern with no resolvable target is reported as `Unresolved`.

Not handled: tsconfig `extends` inheritance, project `references`, `files` /
`include` scoping, package `exports` maps, patterns with more than one `*`,
`node_modules` lookup, or TypeScript's full node/bundler resolution modes.
