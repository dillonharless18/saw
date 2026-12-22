# 86. Claude's thinking goes back only after the same system prompt and tools it was made under

## Context

API cost ticket 12 added Opus 5.6 and Sonnet 5.6. When a request sends a
thinking block back, Anthropic checks that the system prompt, the tools and
every message before the block are what they were when Claude wrote it. The
5.6 models refuse a request that fails this check with a 400 ("bound to a
different conversation"). The 5.5 models may refuse it or let it through.

SAW builds the system prompt and the tools again for each ask. Both can change
mid-chat: accepting a preference or switching Remember My Preferences changes
the system prompt, and the tool list follows SAW's sounds, its scales and the
`remember` tool. The messages themselves only grow at the end, with one
exception: a refused or cut-off reply is taken back from the end
(`ui/model/chat.ts`).

Anthropic's pages offer two answers: keep `system` and `tools` fixed for a
conversation and send every change as a message at the end, or send
`drop_block` under a beta header so that the API drops the stale blocks.

## Decision

- **Each Claude turn records what it was made under**, a fingerprint of the
  system prompt, where its fixed part ends, the tools, and the profile switches
  that shape them, kept with the raw message (`ui/model/claudeProvider.ts`).
- **A turn's thinking goes back only if the request has that same
  fingerprint.** Otherwise its `thinking` and `redacted_thinking` blocks are
  left out of the request and the rest of the turn goes as it arrived. The
  leave-outs depend only on the history and the request, so a turn whose
  thinking does go back always follows exactly the messages, and the same
  previous thinking block, it followed when it was made, which is what
  Anthropic checks. A left-out block can sit between kept ones (a system
  prompt that changes and changes back), and that passes too: the later
  turns were made with it already left out.
- **If Anthropic still refuses**, SAW asks once more with all earlier
  thinking left out, and marks the turn that answers. From then on, thinking
  from before a marked turn is always left out. A second refusal is shown as
  an error, in Anthropic's words.
- What Claude sees does not change: a preference accepted or a sound added
  still reaches it on the next ask, as before.

## Consequences

- A change to the system prompt or the tools costs Claude its reasoning from
  before the change. The request after the change also misses the prompt
  cache from the first turn whose thinking is left out. Later requests send
  the same messages again, so they read the cache.
- No beta is sent, and a chat whose system prompt and tools never change
  sends byte for byte what it did before.
- Moving to append-only changes (system messages for new preferences and
  tools) would keep that reasoning. That is a later choice, since it changes
  when Claude hears of a change.
- A reopened project's chat goes back in words with no thinking (ADR 72), so
  this never applies to it.
