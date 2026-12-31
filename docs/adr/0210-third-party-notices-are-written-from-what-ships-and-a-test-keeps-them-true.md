# 210. Third-party notices are written from what ships, and a test keeps them true

## Context

The licence audit (open-source ticket 01) found 257 crates and packages in the app whose licences ask that their notice travel with it; only CMUdict's and W3C's reached it. The notices must follow the dependencies as they change, with no hand edits, and adding a tool such as `cargo-about` or `cargo-deny` is a new dependency.

## Decision

- **What ships is read, not listed.** The crates are the normal-dependency closure of the `saw` package (the app and both helpers are its binaries) in `cargo metadata --offline --filter-platform aarch64-apple-darwin`, leaving out build, test and macro crates; the npm packages are the lockfile's entries not marked `dev`. Both matched the audit's inventories when written: 258 crates, 12 packages.
- **Each item's text comes from its own files** in the cargo registry or `node_modules`, recognised by the words each licence's text holds. Where there is a choice SAW takes MIT first, then the order in `licenceChoice.ts`; a choice is taken only if all its licences are on the audit's accepted list and all their texts are found. MPL 2.0 items also say where their source is (crates.io and the repository), as MPL 2.0 §3.2 asks.
- **Items that ship no licence file** (the audit's list: the `objc2` family, `symphonia`, `selectors`, `alloc-stdlib`, `dasp_sample`, `midly`, `standardwebhooks`) take a text from `ui/about/thirdParty/overrides/`, named in `overrides.json`. Each was made from text already on the Mac (another crate's copy of the same licence, from the same upstream for `alloc-stdlib`) with the copyright line the audit read upstream. Nothing was downloaded. Each such notice says its text was written out by SAW.
- **Two files are written and committed**: `THIRD-PARTY-NOTICES.md` at the root, which also carries the CMUdict and W3C notices the About window already showed, copied into the app's `Contents/Resources`, and `ui/about/thirdParty/notices.json`, which the About window loads when it opens. Each licence text is stored once.
- **A test keeps them true**: `ui/about/thirdParty/thirdPartyNotices.test.ts` fails when an item has no text or no accepted licence, when the files differ from what ships today, or when an override names nothing that ships. `UPDATE_NOTICES=1 npx vitest run ui/about/thirdParty` writes them again. The release build runs that test first (`beforeBuildCommand`), so a release with out-of-date notices stops.

## Consequences

- Adding or removing a dependency fails the suite until the notices are written again; a dependency under a licence off the list fails it for good, which is the audit's question coming back.
- A new crate with no licence file of its own needs an override, built the same way.
- The release build needs `cargo metadata --offline` to work, so a checkout whose cargo registry was never fetched stops before it builds.
- The page holds the notices in a chunk of their own (about 320 kB, 51 kB gzipped), loaded only when About opens.
