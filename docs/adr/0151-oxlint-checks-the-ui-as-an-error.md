# 151. Oxlint checks the UI as an error

## Context

Guardrails 02. `ui/` (about 1,000 files, tests included) had no lint step. The user approved `oxlint` and `oxlint-tsgolint` as development tools on 2026-12-25. The rule, from the guardrails plan: clean the code first, then turn a check on as an error, and drop a rule that is wrong more than about one time in ten. "Wrong" here means a finding that would be left as it is rather than fixed.

The first run, with Oxlint's `correctness` category, React's hook rules, import cycles and the rules that need types, found 1,278 things in 29 rules. None was a bug in what SAW does.

## Decision

`npm run lint:ui` runs `oxlint --type-aware --deny-warnings --report-unused-disable-directives ui`, and `npm run lint` runs it after Clippy. The rules live in `.oxlintrc.json`.

On, as errors: the `correctness` category of the typescript, unicorn, oxc, react and import plugins; `react-hooks/rules-of-hooks`; `import/no-cycle`; `typescript/no-floating-promises`; `typescript/no-misused-promises` (conditionals and spreads); `typescript/no-unsafe-argument`, `no-unsafe-assignment`, `no-unsafe-call`, `no-unsafe-member-access` and `no-unsafe-return`; `no-unused-vars`, with a leading `_` marking a name left unused on purpose.

Off, each wrong more than one time in ten in SAW (counts from the first run):

| Rule | Findings | Why it is off |
|---|---|---|
| `react-hooks/exhaustive-deps` | 78 | No missing dependency was a bug. 61 asked for a setter or a ref that never changes, passed in from `App`. About 13 are effects keyed on purpose on fewer things than they read (a viewport's fields, a proposal's id, a list's contents), which SAW writes often. |
| `typescript/unbound-method` | 479 | A callback prop declared with method syntax, then destructured. React props never use `this`. |
| `typescript/no-unsafe-assignment`, in tests and `ui/testing/` only | 134 | All 92 outside `SAWPart.js` are in tests, most of them Vitest's matchers (`expect.any`, `expect.objectContaining`), which are typed `any`. It stays on for the app's own code, which had none. |
| `typescript/restrict-template-expressions`, `no-base-to-string` | 101 | Nearly all are tool inputs from Claude, kept `unknown` and checked by each tool's schema, shown in the activity line. The rest are values that are always strings, such as a `FileReader`'s data URL. |
| `typescript/no-misused-spread` | 7 | Spreading a string is how SAW counts characters by code point, on purpose. |
| `no-misused-promises`'s `checksVoidReturn` | 37 | About 25 of the 37 were read, and each callee catches its own failure and says so on screen; the rest pass the same helpers (`showSetting`, `editOrSay`, `showOrSay`). |
| `react/refs`, `react/set-state-in-effect`, `react/immutability` | 94 | The React Compiler's rules. SAW does not use the compiler, and keeps the latest props in a ref during render on purpose. |
| `react/jsx-key`, in tests only | 8 | All in tests: pairs of a label and an element, never rendered as a list. It stays on for the app's own code. |

`ui/synthesizerV/SAWPart.js` is a script for Synthesizer V's own JavaScript host, whose `SV` object has no types and which calls the script's top-level functions itself. The `no-unsafe-*` rules and `no-unused-vars` are off for that one file. Oxlint's automatic fix on it would also have removed its `catch` bindings, which older script hosts may not accept: no fix is applied without reading it.

An exception is `// oxlint-disable-next-line <rule> -- <reason>` on the line before. One that no longer catches anything fails the check. `react-hooks/rules-of-hooks` is kept although all three of its findings are exceptions: the ticket names React's hook rules, and the three come from two old test helpers whose names break React's convention, not from a pattern new code repeats, unlike the effects that sink `exhaustive-deps`. There are five exceptions in all: three calls of two test setup helpers named like hooks (`useCanvasStandIn`, `useFixedRollSize`) outside a component, a scripted reply that fails before its first event, and the fake Synthesizer V host running `SAWPart.js` through `new Function`.

Considered and not taken:
- **Renaming the two test helpers** so they no longer look like hooks: about 150 test files call them, for three findings.
- **Keeping `exhaustive-deps` and adding the 61 values.** They change nothing at run time, and each new hook written in SAW's way would add more.
- **ESLint with typescript-eslint.** Slower, and `ast-grep` (guardrails 03) holds SAW's own rules.

## Consequences

- A floating promise, an import cycle, a hook called out of place, a value of type `any` used without a type, and Oxlint's correctness findings fail `npm run lint` and `npm run test:all`.
- The check takes about 1 s over `ui/`, warm or cold; without types it is 0.26 s.
- The cleaning found one real typing hole and fixed it: `claudeProvider.ts` named its message stream as `ReturnType` of the SDK's generic `stream` method, which TypeScript resolves to `any`, so nothing about the stream was checked. It now uses the SDK's `BetaMessageStream`.
- Fire-and-forget calls through `showOrSay`, `editOrSay` and `stepOrSay`, which never reject, are marked `void`, as `edit` already was.
