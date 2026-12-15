# 66. The preferences Claude remembers are kept in SAW's own folder and sent in the system prompt

## Context

Assistant-parity decision 6: with the switch Remember My Preferences on, Claude
is sent a short list of facts about the user with each message, and may propose
more, each kept only on the user's yes. The facts are about the user, not a
project, and serve every project (as taught sounds do, ADR 61).

## Decision

- The switch is `rememberMyPreferences` in `settings.json`, off by default.
- The facts are `preferences.json` in SAW's own folder (`files::config_folder`),
  format `saw-preferences`, version 1: a list of `{text, added}`, `added` being
  the user's local day (`YYYY-MM-DD`), given by the page.
- A missing file is an empty list. A file SAW cannot read, or one a newer SAW
  wrote, is refused in words naming it, and every change to the list (Delete
  All too) is refused while it is there, so it is never written over.
- Turning the switch off leaves the file as it is.
- The page reads the switch, and with it on the facts, at each message. On, the
  system prompt gains guidance and a `<preferences>` block, each fact's words
  quoted as in JSON with `<` and `>` escaped, and the tool `remember` is
  offered. Off, the system prompt is exactly as before and `remember` is not
  offered.
- The block holds at most 2,000 characters of facts: the newest that fit, in the
  order they were added, and a line saying how many older ones were left out.
- `remember` is not strict and does not wait: it shows a card and returns. The
  card keeps the fact only when the user accepts it. Cards are not kept with the
  saved conversation.

## Consequences

- A change to the facts in Settings reaches Claude with the next message.
- Claude cannot edit or delete facts, nor turn the switch: both are the user's.
