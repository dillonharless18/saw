# 72. Claude gets the saved conversation back in words, with a saved summary past a size

## Context

A reopened project showed the earlier conversation, but Claude started
without it (v1's decision, reversed by the user on 2026-12-16 in
chat-reliability). The chat file keeps only what the user saw (ADR 5): the
words, and each tool call in the words of the step list, with no raw tool
calls, results or thinking, and the API cannot take a past session's
thinking or tool calls back without their ids and signatures.

## Decision

On the first ask after a project opens, the saved conversation goes before
it as one user message, `<earlier_conversation>`, a transcript in order:
the user's words, Claude's replies, SAW's notices, and under each reply
its steps, how its proposal ended, its settings changes, its checklist and
lyrics cards, and its pictures named but not resent
(`ui/chat/restoredHistory.ts`). The API joins it with the ask into one
user turn. A transcript, not rebuilt assistant turns, because a rebuilt
turn would need provider-specific content the file does not have, and
notices or two replies in a row would break the turns' order.

Its size is estimated at three characters a token, which errs high: SAW
has no count before a call. Within 24,000 tokens it goes whole. Past that,
the newest entries within 12,000 go in full and the older ones as a
summary made by one tool-less call to the same model, saved in the chat
file as `summary: { text, covers }`, `covers` being how many entries from
the first it stands for. A later reopen reuses it, and makes a new one,
from it and the next older entries, only when what follows it is again
past the limit. A summary standing for more entries than the file holds is
left out on open.

## Consequences

- `summary` is optional and added with no version bump: a file without it
  reads as none; an older SAW ignores it.
- Clear chat empties the summary with the conversation.
- The first ask, summary call included, is shown in the chat's cost
  details; it writes the 1-hour cache, so later asks read it cheaply.
- A failed summary call fails the ask with the usual notice; the next ask
  tries again. Stopping during it stops the ask, and restoring waits for
  the next ask.
