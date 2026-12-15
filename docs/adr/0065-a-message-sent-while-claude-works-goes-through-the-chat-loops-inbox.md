# 65. A message sent while Claude works goes through the chat loop's inbox

## Context

Chat-interrupt (2026-11-22) made a message sent mid-reply stop the reply and
start again with the new message. Assistant-parity 05 asks for what Claude
Code does instead: the message joins the running turn, and Stop stays its own
button. The user asked for "a proper seam there".

## Decision

- `ui/model/chat.ts` owns an **inbox** (`createInbox()`: `put`, `takeAll`) for
  messages sent while a reply runs. Each reply in flight holds its own.
- The chat panel only puts messages in it, and shows each in the chat at once.
- `ask()` only takes them out, all at once, before each streamed turn (so
  after the tool calls running when they were sent), and adds each to the
  conversation as a user message marked as sent mid-task. The provider knows
  nothing of it.
- What is still in the inbox when an exchange ends is taken once more. A
  stopped exchange keeps it in Claude's memory, after the stopped note. Any
  other ending hands it back as `unread`, and the panel starts a new reply
  with it at once: that is a message sent while Claude had only text left to
  write. An exchange Claude's memory forgets (a refused or cut-off turn) hands
  back the messages it had taken in too.
- A message sent after Stop, while the stopped reply is still ending, does
  not go into its inbox: the panel holds it and asks it as a new message once
  that reply ends.
- A message the panel cannot put in the running turn's words, one with
  pictures while a question card waits, leaves the card not answered so the
  turn can go on to take it.

## Consequences

- Stop, Esc and ⌘. are the only ways to stop a reply.
- A mid-task message carries no `<project_context>` of its own; the turn's
  context stands.
- A reply that fails takes its unread messages out of Claude's memory with
  its question; they stay on screen.
