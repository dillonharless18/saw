# 190. A notice knows who said it, and the export notice is a step function

## Context

Architecture review 2026-12-28, pattern E with change 5, and pattern A with change 1; architecture-review tickets 11 and 12. The line at the top of the window was `string | null`. Hooks decided whether it was theirs to clear by comparing its opening words, and `AppNotice` chose a button by comparing whole sentences. Four refusals were cleared by an unrelated success whose heading began with the same words. The export's notice kept what it had said so far in six refs and a state, and its rules were tested only by mounting the app.

## Decision

- **A notice is `{ from, words, action? }`** (`ui/notice.ts`). `from` names the sayer: a constant in each hook, and for a refused change `refusal(heading)`. Names are compared whole.
- **`noticeAfter(now, event)`** decides what the line shows next. The events are the things hooks did to the line: say, say if the line is empty, say in place of one's own, join (the joined words are the joiner's), clear one's own, let go of one's own (words stay, button and claim go), empty. Hooks get `tell(event)`; App runs it through `noticeAfter`.
- **The button comes with the notice** as an `action`: teach your sounds, Show in Finder, Restart, the word-stress list's action. Restart also needs the stop it came with to still be the stop of the project shown.
- **The export's notice is `exportStep(state, event) -> { next, action }`** (`ui/exportNotice.ts`), in the shape of `leavingStep` (`ui/leaving.ts`). The action says what to tell the line and whether to start or stop the 15 s timer. `useExportNotice` keeps the state and the timer and carries the action out. Its rules are tested by playing events through `exportStep` and `noticeAfter`.

Considered and not taken:
- **A separate name for each of the 40 refused changes.** The heading already names what was refused; a second name would double every call.
- **Several actions per export step.** Every step needs at most one thing told and one timer change, so one action record holds both.

## Consequences

- Rewording a notice no longer changes who may clear it or which button it shows.
- A refusal now stays until replaced or dismissed when an unrelated action with a similar heading succeeds (the four cases are in the commit for ticket 11).
- Whether the same shape suits tone, the chat turn, dictation, the saved conversation, project files and taught sounds is the user's call, from the trial's report.
