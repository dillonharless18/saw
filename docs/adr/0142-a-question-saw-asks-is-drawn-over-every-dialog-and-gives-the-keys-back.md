# 142. A question SAW asks is drawn over every dialog, and gives the keys back to the one under it

## Context

Some questions come up without the user opening anything: "Save the
project first?" when Claude imports audio into a project never saved,
the question asked before leaving when SAW is quit, "Apply what you
taught to the take?" when Teach Your Sounds closes, "Discard the proposal?" after a
hand step. Only the leaving question was drawn over an enlarged picture
(layer 101, since bugs 388). The others sat at layer 10, under the
picture (30) and under Fades, which is drawn later into the page's body
at the same layer. The keys stayed in the dialog underneath, so one
Escape could close it and cancel the question the user never saw
(bugs 562).

## Decision

- **Every question is drawn through `AskedOnTop`** (`ui/AskedOnTop.tsx`),
  at bug 388's layer (`.dialog-backdrop.asked-on-top`): the leaving
  question, Save first, Include silent tracks, Discard the proposal and
  Apply to the take. The layer is above the picture and Fades.
- **A dialog drawn deep in the page goes inert while a question is
  asked.** `App` passes `aQuestionIsAsked` (`ui/app/appWindows.ts`)
  through `DialogsOverTheWindow`, and `useDrawnOverTheWindow` draws every
  such dialog inside a holder that is `inert` then. A Tab cannot leave
  the question for the dialog under it, and that dialog's own Escape
  cannot run, so one Escape answers only the question (by the key rules,
  ADR 138). The holder is always there, so the dialog is never drawn
  anew and keeps what was typed in it.
- **The keys go back to what held them when the question came**, once it
  goes and nothing else has taken them, by pointer or keyboard alike: an
  unasked question has no opener (ADR 110 is about openers). With no
  dialog under it, they go back to, say, the chat box the user was
  typing in.
  A question asked while another holds the keys takes over what that one
  owes, so the keys still go back to the first owner when one question
  replaces another.
- **The take's question waits behind any other question.** "Apply what
  you taught to the take?" (asked when Teach Your Sounds closes) is a
  sheet in the key rules, which hear sheets before questions; drawn
  under Claude's Save first, one Escape would answer it instead. So it
  is hidden and not counted while another question is asked
  (`theTakeQuestionWaits`), and comes back once that is answered.

## Consequences

- Questions other than the leaving one are drawn inside `<main>`, which
  is inert under the loading screen. None can be asked there: Save first
  and Include silent tracks need the file work the open holds, and the
  others need the keys or a take.
- A new question drawn with `AskedOnTop` is added to `WindowsUp` and to
  `aQuestionIsAsked`, which `aDialogIsUp` is built on, to make the dialogs
  under it inert. Apply to the take counts as a question and, for the key
  rules, as a sheet.
