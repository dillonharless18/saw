# 194. A lyrics card the user started has no Claude's words, and only its chat file says version 6

Amends ADR 44.

## Context

Lyrics 18 lets the user start a lyrics card from their own words: New Lyrics in the Lyrics list, or Claude making a card of words the user gave it (`propose_lyrics` with `written_by: "user"`). Until now every card held Claude's words beside the user's, and the Lyrics list, the Yours / Claude's switch and what Claude is told all named those words Claude's. A card the user started must never say Claude wrote it.

## Decision

- **A card's `claudes` is left out when the user started it.** The chat file holds no Claude's words for that card; the UI's `LyricsCard.claudes` is optional. Its history is its saved versions alone, numbered from 1, the first the user's own; it shows no switch, and Claude is told it was started by the user (in the context and in `lyrics_list`'s `started_by`).
- **The chat file is version 6 only when it holds such a card.** A chat whose cards all have Claude's words is still written as version 5, exactly as before, so every older song and every chat without a card of the user's opens in an older SAW as it did.
- **Reading is unchanged for older files.** A version 5 file's cards all have `claudes` and open with them.

## Consequences

- An older SAW (reading up to version 5) opening a chat that holds a card the user started refuses the chat file as made by a newer SAW, rather than showing the user's words as Claude's original. It shows the conversation as empty and says the chat file will be replaced when the conversation is next saved: chatting in that older SAW then writes over it, and the user's cards with it. The music file is not affected.
- A new SAW reads both versions.
