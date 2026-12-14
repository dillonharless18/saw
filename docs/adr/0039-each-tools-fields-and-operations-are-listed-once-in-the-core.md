# 39. Each tool's fields and operations are listed once, in the core

## Context

A tool that SAW's assistant and outside apps both use was described in
three places: the core's reader (`saw_core::tool_input`), the page's
strict schema (`ui/model/tools.ts`) and saw-mcp's schema
(`crates/saw-mcp/src/tools.rs`). Nothing tied them together, so four of
the mixer's additions (pan, reverb send, master volume, the reverb's size
and mix) reached the core and the page but not saw-mcp, and outside apps
could not use them (Investigator run 12, V1; bug 71). The user asked for
one list rather than three copies checked against each other.

## Decision

- **The core owns one table, `crates/saw-core/src/tool_input/tools.json`.**
  Each tool the core reads has an entry with its `fields`, in the order
  the page shows them, its `operations` where it has an operation field,
  and the page's placeholders (`unused`, `switches`), which were the
  table's first use. The core reads it with `include_str!` and gives
  `fields_of` and `operations_of`; the page imports the same file, as it
  imported the placeholders.
- **Both tool sets are built from it.** The page's `propertiesOf` and
  saw-mcp's `listed_fields` take each listed field's form from their
  own side and refuse to build when a listed field has no form, or (on
  the page) when a form names a field not listed. Each `operation` enum
  is the listed operations. The page's `required` is the listed fields.
- **The forms stay each side's.** ADR 31 and ADR 37 still hold: the
  page's fields are strict, all required, with stated empty values;
  saw-mcp's are optional, in its own words. The list fixes which fields
  and operations exist, not how each side describes them.
- **What outside apps are not offered is named in saw-mcp:**
  `change_clip import` (it needs SAW's file panel) and `write_notes` and
  `copy_bars` `extend` (an app's calls join its own proposal until
  `finish_proposal`). saw-mcp's schema test names the same exceptions.
- **The core's readers stay hand-written,** matching operation names in
  code. Tests tie them to the list: every listed operation is read and an
  unlisted one refused, the transform table's names are the list in its
  order, and every field a shared case sends to a reader is listed.

## Consequences

- A new field or operation goes into `tools.json` first. Until both the
  page and saw-mcp give it a form, or saw-mcp names it as not offered,
  their tools do not build and every test that builds them fails.
- TypeScript sees the listed operations as `string[]`, since a JSON
  import carries no literal types. The fake core's operation tables, and
  the chat's words for each change_track and change_clip operation, are
  checked against the list when their modules load instead
  (`everyListedOperation`, in `ui/model/toolRequests.ts`).
- A field a reader reads but the list leaves out is offered by neither
  side; only the shared cases catch it.
