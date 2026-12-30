# 44. The project's lyrics are kept in the chat file, apart from the conversation

## Context

Lyrics ticket 02 put each lyrics card inside the chat entry that showed
it, as Claude's words and the user's. Ticket 03 keeps every card in one
place, the Lyrics list, with each version the user saved, while the card
also stays in the chat. Clear chat empties the conversation, and the
user asked that the cards be kept, so a card that lives only in a chat
entry would be lost with it.

## Decision

- **The chat file holds a `lyrics` list beside `entries` and
  `set_aside`.** Each card has a number, the time it was made, Claude's
  words, the user's words as they are now, and its saved versions in
  order, each with the time it was saved. Times are milliseconds since
  1970, made by the UI. Nothing removes a version.
- **A chat entry holds its cards' numbers,** so a card is kept once and
  shown both in the chat and in the list. Clear chat empties the entries
  and keeps the list; a conversation holding only lyrics still waits for
  the project's first save.
- **The list rides on the chat file's save,** rather than a file of its
  own, so it shares the conversation's handling of an untitled project,
  of music not yet saved and of writes in flight. Its lines count toward
  the chat file's item limit, and two cards with one number are refused.
- **The chat file is version 4.** A version 3 file's cards, which sat in
  their entries, are lifted into the list when it opens, numbered in
  order, made when the file was last written, with the user's edit, if any, as
  their one saved version. A SAW that reads up to version 3 refuses a
  version 4 file as newer instead of reading its numbers as cards.

## Consequences

- The UI keeps the list as state beside the earlier conversation and
  sends both with each chat save.
- Claude's `lyrics_list` tool and the context name cards by these
  numbers.

- Amended by ADR 194: a card the user started has no Claude's words, and a chat file holding one is version 6.
