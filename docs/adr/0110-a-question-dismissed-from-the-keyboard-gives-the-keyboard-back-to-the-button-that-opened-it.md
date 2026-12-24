# 110. A question dismissed from the keyboard gives the keyboard back to the button that opened it

## Context

Three questions in the page confirm a loss that cannot be undone: Clear
chat, Delete All preferences and deleting a saved lens. Each opens with
the keyboard on the button that keeps things (bugs 433). Dismissing one
took that button off the page, so the keyboard fell to the page as a
whole: someone working by keyboard had to Tab from the top again, and
with a proposal open a second Return accepted it, because Return with no
control holding the keyboard accepts (bugs 436).

Elsewhere, a control pressed with the pointer gives the keys back to the
app (`ui/givingKeysBack.ts`), so that Space and the letters go on
working after a click.

The button that opens each question is not there to take the keyboard at
the moment the question is dismissed. Clear chat is disabled while its
question is up. Delete All and a lens's Delete are taken off the page
while theirs is up, and a new button is drawn when it closes. So
remembering which element had the keyboard when the question opened, and
focusing it on dismissal, would focus a disabled button or one that is
no longer on the page.

## Decision

- **One hook, `useKeysBackToOpener(close)` in `ui/givingKeysBack.ts`,
  holds the rule.** It gives a ref for the button that opens the
  question, and `dismiss(from)`, which closes the question. When `from`
  is `"keyboard"` it puts the keyboard on the opener in an effect, after
  the page has drawn the opener again.
- **The question says where it was dismissed from.** A click whose
  `detail` is 0 was a key pressed on the button and is `"keyboard"`; any
  other click is `"pointer"` (`dismissingOnClick`, the same test
  `clickGivingKeysBack` makes). Escape, in a question that takes it, is
  `"keyboard"` (`dismissingOnEscape`). Of the three only Clear chat
  takes Escape: in Settings it closes the window, and in the Lens panel
  it is the app's.
- **After a pointer click nothing is focused.** The keeping button goes
  with the question, the keyboard falls to the page, and the app's keys
  work, as after any other click.
- **Confirming is left as it was.** In all three the opener is gone or
  disabled once the thing is done: there is nothing left to clear or
  delete.
- **Each question's element names its warning as its description**
  (`aria-describedby`), so a screen reader can say what would be lost.
  Clear chat is an `alertdialog`, whose description is read as the
  keyboard enters it. The other two are a `group`, whose description a
  screen reader may not read, so their keeping button, where the
  keyboard lands, names the warning as its own description too.

## Consequences

- A new question in the page that takes the keyboard when it opens
  should use the hook, and hand `dismiss` to its keeping button through
  `dismissingOnClick`.
- If the opener cannot take the keyboard when the question closes (it
  is disabled, or not on the page), the keyboard falls to the page, as
  it did before. None of the three can be dismissed in that state:
  Clear chat is disabled only while Claude answers or there is nothing
  to clear, and its question is called off when an answer starts.
- The rule covers these three questions only. Where the keyboard goes
  when any other box opens or closes (a dialog, a small window, the
  saved lens's Rename form) is not decided here.
- A keyboard dismissal draws the owning component once more, to clear
  what the opener was owed.
- No screen reader was run. Chrome's accessibility tree carries the
  description for Clear chat's question and for Delete All's question
  and its Cancel, the two questions looked at there. A screen reader
  that does read a group's description would say the warning of those
  two questions twice.
- Return held down on a keeping button dismisses the question, and each
  repeat of the key then presses whichever button has the keyboard, so
  the question opens and closes until the key is let go (bugs 479). It
  never reaches the button that deletes.
