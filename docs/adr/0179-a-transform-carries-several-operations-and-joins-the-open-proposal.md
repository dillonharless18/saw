# 179. A transform carries several operations and joins the open proposal

Amends ADR 11: the assistant's transform joins the open proposal, and a joined transform pairs its notes.

## Context

`transform_notes` took one operation, and each call opened a new proposal, setting the one before aside. "Up a fifth and softer" could not be one call, so Claude was told to write the result out with `write_notes`: hundreds of output tokens for a part of eight bars, and a chance to mistype a note, which is what the transform exists to avoid. Quantise with snap_ends took two proposals, and "the hats softer and the bass up an octave" either two proposals or the notes written out. The user asked for it to be faster and cheaper (v1-scoping 08, 2026-12-26).

## Decision

- **One call carries a list of operations, done in order to the same notes.** The notes are chosen once; each note is run through the operations in turn, and the proposal pairs it with what it finally becomes, so the card counts it once. A list of one proposes what the single operation proposed.
- **One call carries at most `MAX_TRANSFORM_OPERATIONS` operations** (in `saw-core`; the user set it to 20 on 2026-12-28). Each operation runs over every note the call targets, so the limit bounds the work one call may ask for. A longer list is refused whole, before any note is read, with words that name the limit and say the rest can go in another call, which joins the open proposal. The limit holds for Claude in SAW and for outside apps alike; the core checks it where every way in meets, and reading the tool's input and Claude's transform command check it first. Outside apps' schema states it as `maxItems`; Claude's does not, since the page cannot read the core's constant and the refusal names it.
- **Each operation keeps its own fields.** `operations` is a list of objects with the fields one operation had (`operation`, `semitones`, `step`, `count`, `velocity`, `percent`), every one required with its stated empty value, as before. The tool table's `each` gives their placeholders, and the core reads them, so the page and outside apps need no new placeholder code. A text mini-language would be shorter to send but would replace the words Claude reads for each operation.
- **Quantise and swing work from where the earlier operations left the note**, not from where the project holds it.
- **A transform joins the open proposal as `write_notes` does.** The app passes the proposal to join: the one opened while answering, or, with `extend`, the one open from an earlier message. A track the proposal does not change yet gets the transform's own part; a track it already changes is transformed as proposed, each note in the project paired with what it finally becomes. A proposal with labelled variations still refuses a transform. Outside apps' transforms join their own open proposal until they finish it, as before, and are offered no `extend`, as with `write_notes`.
- **The answer says what each operation did, in order**, and no longer that another call starts again.

## Consequences

- "Up a fifth and softer" over eight bars of eighths is 343 characters of tool input, against 1,419 written out with `write_notes` (v1-scoping 08's plan has the count).
- The fixed text Claude is sent shrinks by 78 characters: the system prompt drops the rules that sent Claude to `write_notes` or two proposals.
- A call in the old shape, one `operation` and its fields, is refused with what the tool needs. Saved chats name their transforms as before: the activity line reads only the target, the track and the bars.
- The card of an outside app's transform joined onto a track it had already transformed counted each note twice, as removed and new; it now counts it once.
