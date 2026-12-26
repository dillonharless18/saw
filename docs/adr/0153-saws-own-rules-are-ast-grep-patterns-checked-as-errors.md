# 153. SAW's own rules are ast-grep patterns, checked as errors

## Context

Guardrails 03. Clippy (guardrails 01 and 05) and Oxlint (ADR 151) hold the general rules. SAW also has rules of its own that reviewers kept writing out by hand. The user approved `@ast-grep/cli` as a development tool on 2026-12-25.

The 2,677 Standards findings in the relay's record were grouped by what they were about. Most need judgement (a name that says the wrong thing, a test that cannot fail on its bug, copied code). The ones a syntax pattern can hold, and that came up three times or more or are stated as rules, are below.

## Decision

`npm run lint:rules` runs `ast-grep test` (each rule's own passing and failing examples, in `ast-grep/tests/`), then `ast-grep scan` over `ui/`, `crates/` and `src-tauri/`. Every rule is an error, and `npm run lint` runs it after Oxlint. The rules live in `ast-grep/rules/`, one file a rule. A rule has one language, and a `.ts` file cannot be read as TSX (`<T>(…) =>`), so a UI rule's file holds a TypeScript and a TSX copy.

| Rule | Findings before the clean |
|---|---|
| `no-comments`: no comment in the UI or Rust, apart from directives a tool reads (`oxlint-disable-next-line`, `@ts-expect-error`, a `///` reference, `@vite-ignore`) | 139, all in the UI; Rust had none |
| `theme-css-through-its-helper`: only `ui/testing/themeRules.ts` reads `theme.css`; tests take `themeText`, `rule`, `declares` or `token` from it | 3 |
| `no-stateful-module-regex`: a module-level regex with `g` or `y` is never used with `test`, `exec` or `lastIndex` | 0 |
| `one-string-comparer`: no copy of `a < b ? -1 : a > b ? 1 : 0` beside `inTextOrder` | 0 |
| `scratch-paths-are-removed-by-their-crate`: a path bound from `scratch(…)` is not removed by hand in the same block | 0 |
| `tauri-only-through-the-bridge`: only `ui/bridge.ts` and the check copy's shell, `ui/check/` (ADR 152), import `@tauri-apps` | 0 |
| `model-imports-no-react`: `ui/model/`, the functional core, imports no React | 0 |

The rules at 0 were cleaned by earlier work (bug 356, Cleaner 32) or have always held; the check keeps them so.

An exception is a file in the rule's `ignores`, named in its message or note with the reason. There is no ignore comment: a comment would break `no-comments`.

The program is run from `node_modules/@ast-grep/cli-darwin-arm64/`. npm installs here with `--ignore-scripts`, so the package's script that would put the program at `node_modules/.bin/ast-grep` never runs, and the script left in its place would start a second process each time. No rule sets `customLanguages` or `libraryPath`, which load native code (GHSA-xx6h-xcfw-vf5j, GHSA-cmvf-x8f7-rvp6).

Considered and not taken:
- **A module-level regex with `g` or `y` at all.** All six in the UI went through `replace`, `match` or `matchAll`, which reset or copy the regex: six findings, none a bug.
- **Every `remove_dir_all` in a test.** Most remove folders under `CARGO_TARGET_TMPDIR`, which ADR 119 leaves to the build folder. Against the code before Cleaner 32, the rule taken finds 3 of the 13 removals it made; the other 10 were in `Drop` impls of a struct holding the path, which a pattern cannot tie to `scratch`.
- **`mod` lines and imports in alphabetical order** (9 findings and 4). ast-grep matches one node and cannot compare siblings.
- **`expect(getBy…(…)).toBeTruthy()`, which cannot fail** (bug 436's note): a pattern holds it, but there are 379 today.
- **Moving the source-reading tests over.** The UI tests that read source files, and `saw-test-folders`' own, check text a pattern cannot see as syntax (strings in `.rs` files, imports followed across files, CSS), so the rule would not get simpler.

## Consequences

- A comment, a second reading of `theme.css`, a stateful module-level regex, a copied comparer, a hand removal of a scratch path, a Tauri import past the bridge or React in `ui/model` fails `npm run lint` and `npm run test:all`.
- The check takes about 0.4 s.
- On an Intel Mac the program's path is `cli-darwin-x64`.
