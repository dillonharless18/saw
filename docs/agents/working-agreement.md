# Working agreement

These are the rules for work in SAW, whether it is a ticket, an ad-hoc change or a leg of a relay. When the user says something different, follow the user.

## Every change, in order

1. **Plan.** Before any code, write `local_documentation/<feature>/plans/<NN>-<slug>.md`. An ad-hoc change gets its own feature folder. The plan covers what gets built, the seams for tests, the tidy, and the decisions.
2. **Branch.** Create `<feature>-<NN>-<slug>` from `main`.
3. **Tidy first.** Use the skill `tidy-first`. The tidy gets its own commit with structure changes only.
4. **Tests first.** Use the skill `mattpocock-skills:tdd` at the seams the plan names. Where a test would cost more than it shows, skip it and say so in the plan. If you are unsure, ask the user. A hand check that needs only what SAW Check can do (ADR 154: the page, the Rust core, save, open, export judged by numbers, pictures) becomes steps in the `smoke` script in `ui/check/scripts.ts`: each milestone's check runs it, a failure there holds the stable copy back (ADR 158), and the report lists it as checked by SAW Check, not as a hand check.
5. **Checks.** As you go, run `npx tsc --noEmit -p .` and single test files. Before the review, run the affected tests. See [Checks](#checks).
6. **Commit, then the two-agent review.** Use the skill `mattpocock-skills:code-review`, with `main` as the fixed point and the ticket as the spec. It runs two reviewers in parallel, **Standards** and **Spec**. Wait for both. Fix every real finding in further commits, then rerun the affected tests, or the full suite if the change touches the test setup (see [Checks](#checks)). The plan gets a `## Review` section with a `### Standards` part and a `### Spec` part, each saying what that reviewer found, what you fixed, and what you left and why.
7. **Report** (see [Reports](#reports)). The user hand-checks the work and says "merge". Then run `git switch main && git merge --ff-only <branch>`.

The definition of done: every acceptance criterion is met by a passing test, or the plan says why it has none. Claude's version is built. The affected tests, Clippy, Oxlint and SAW's own rules are green, and the full suite is green before the merge: in a relay the coordinator runs it, and otherwise you run it before the report. The review has no must-fix open.

## Checks

The Rust tests run with `cargo nextest run`, which runs each test in its own process, across every crate at once. Each crate's integration tests are one test program, `tests/all/`, with one module per file.

Every command builds the whole workspace once and picks tests with a filter (`-E`). Never select crates with `-p`: cargo then works out the dependencies' features for that selection alone, so shared dependencies build a second time (9 to 26 crates, 18 to 52 s, measured).

- **One file's tests:** `cargo nextest run --workspace -E 'package(<crate>) & binary(all) & test(/^<file>::/)'`, for example `cargo nextest run --workspace -E 'package(saw-core) & binary(all) & test(/^loop_repeats::/)'`. One test: `test(=<file>::<test>)` in place of the `test(...)` part.
- **One crate's tests:** `cargo nextest run --workspace -E 'package(<crate>)'`. Several crates: join them with `|`, for example `-E 'package(saw-engine) | package(saw)'` (`src-tauri`'s package is `saw`).
- **Lint:** `npm run lint` runs Clippy, then Oxlint, then SAW's own rules. Run it once a change touches any Rust, with the affected tests.
  - Clippy: over the whole workspace with tests, warnings as errors. The rules live in `[workspace.lints]` in `Cargo.toml` and in `clippy.toml`. An exception is `#[expect(<lint>, reason = "…")]`, never `#[allow]`. About 18 s from nothing, 2 to 3 s warm.
  - Oxlint: `npm run lint:ui`, over `ui/` with tests, with types, warnings as errors. Run it once a change touches any UI input. The rules live in `.oxlintrc.json`; why each one is on or off is in ADR 151. An exception is `// oxlint-disable-next-line <rule> -- <reason>` on the line before, and one that no longer catches anything fails the check. About 1 s, warm or cold.
  - SAW's own rules: `npm run lint:rules`, ast-grep over `ui/`, `crates/` and `src-tauri/`, after each rule's own examples. The rules live in `ast-grep/rules/`, their examples in `ast-grep/tests/`; why each one is on is in ADR 153. About 0.4 s. Then `scripts/sound-files-tracked.mjs` fails if git tracks a sound file outside its short allow-list (ADR 206); about 0.3 s.
- **The affected tests:** the Rust tests of every crate the change touches, plus every crate that depends on one: `cargo nextest run --workspace -E 'rdeps(<crate>)'`, one `rdeps(...)` per crate touched, joined with `|`, for example `-E 'rdeps(saw-disk) | rdeps(saw-mcp)'`. `rdeps` includes the crate itself and finds its dependents from the `Cargo.toml` files. Add `npx tsc --noEmit -p .`, `npm run lint:ui` and `npx vitest run` if the change touches a UI input. A change only to the UI runs no Rust. UI inputs are everything except Rust-only files and docs, and include the `.json` files under `crates/`, which `ui/` imports.
- **A UI test that fails only in some file orders:** the UI tests share workers across files, so one file can leave state behind for the next. `npx vitest run --sequence.shuffle.files` runs the files in a random order and prints its seed; add `--sequence.seed=<seed>` beside it to run that order again.
- **The full suite:** `npm run test:all`: Clippy, Oxlint and SAW's own rules, then the Rust tests, then the UI tests. The coordinator runs it before each merge. A leg runs it only when it changes the test setup itself (a `Cargo.toml` profile, `package.json`'s scripts, the test layout or this section).
- **Doctests:** nextest skips them. The workspace has none. If one is added, `test:all` also runs `cargo test --workspace --doc`.

Test and dev builds are lightly optimised (`opt-level = 1` in the workspace `Cargo.toml`), with debug assertions and overflow checks kept on, so arithmetic that overflows still panics in tests. Release builds are unchanged.

## Claude's version

Anything the user can do by hand, the in-app Claude can also do. It is built in the same ticket, never later. That means a tool or a tool operation, guidance in the system prompt, and tests. Five things are exempt: play, stop and the playhead; undo and redo; saving, opening or creating projects; letting outside AI apps in, which is the on-switch, each app's permission and the Settings window's AI Apps pane; and the app settings that govern Claude, protect your work from it, or are about you and your Mac. Granting or taking back outside apps' access is the user's alone, so SAW's assistant cannot let apps in (mcp-native plan C3). The app settings Claude may not change are Ask Before Discarding a Proposal, Undo Claude's Mix Changes, Remember My Preferences and the preferences it lists (Claude may only propose one, as a card the user accepts), how hard Claude thinks, Cheaper Model for Small Jobs, its tool-call cap, Let AI Apps Connect, the dictation timeout, Reopen Last Project and the microphone; it may change those about the sound and the look, such as the click and the theme (the user, 2026-12-14, settings 01).

A tool whose call changes the project at once, with no proposal in between, is strict; the others are not (ADR 31). Anthropic's API compiles the strict tools into one grammar only within limits. Across the strict tools together:

- there are at most 20 of them;
- at most 16 fields can be of more than one type;
- their schemas, without descriptions, come to at most 3,000 characters (the user, 2026-12-14). The API's own limit on the grammar's size is unpublished: the twelve tools were refused at 4,467.

No field of any tool is optional (the API's third limit is 24). A field that is not in use takes a stated empty value (`0`, `""`, `"unchanged"` or `-1`), never null. The test "within what Anthropic's API will compile" in `ui/chat/settings.test.tsx` counts all of this.

What SAW sends with every request has a size budget, in `ui/chat/fixedTextBudget.test.tsx`, so put a feature's guidance where it costs least: in its tool's description, result or refusal. The system prompt holds only rules about *when*, that span tools. A rarely used tool is deferred behind tool search (once api-cost 16 is in). Raising the budget or a tool's cap is a deliberate line in a commit message, with its reason.

The tests talk to a scripted provider, never the real API. So if the chat was not tried against the real API, the report says so.

## The app

The user starts the app with `npm run tauri dev -- --no-watch` and the user stops it. Start nothing that runs it. Stop no process you did not start. Running `pgrep -fl "tauri dev"` prints a line while the app is running.

Rust changes reach the app only after a full quit and restart. The UI reloads whenever its files change, so switching branches changes the app the user is running.

## Decisions

- **Engineering choices are yours.** Make them, record them in the plan, and list them in the report.
- **What the product does is the user's choice.** If the ticket and the feature's `plan.md` do not settle it, ask, with your recommendation.
- **A new dependency needs the user's OK first.** That covers a crate, an npm package or a download. The OK is recorded in the feature's `plan.md`.
- **Keep it small and focused.** Deliver the ticket. Anything else you notice goes in the report as a follow-up.

## Git

- Nothing is pushed. There is no remote.
- `main` moves only by fast-forward, and only on the user's word. A user who starts a relay has given that word for its legs.
- `local_documentation/` is gitignored and never committed.
- Commit messages end with the attribution line your session gives.

## Tickets

Tickets live in `local_documentation/<feature>/issues/` (see `issue-tracker.md`). The status line is `**Status:** <value>`, and the values used here are:

- `ready-for-agent`: written and approved;
- `done (merged YYYY-MM-DD)`: on `main`, with its acceptance criteria ticked;
- `wontfix`: dropped and kept for the record.

## Reports

A report has these headings, in this order:

1. **What it does**
2. **Decisions for you**, each with a recommendation
3. **Things I decided that you didn't ask for**
4. **What you need to do**: each hand check, with what to try and what should happen, and whether the app needs a full quit and restart
5. **From the code review**
6. **Next**

Say plainly what you have not seen or heard running.
