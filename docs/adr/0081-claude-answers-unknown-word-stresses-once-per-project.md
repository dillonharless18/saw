# 81. Claude answers the word stresses the dictionaries don't know, once per project

## Context

Musician systems ticket 10. The lyric stress checker (ADR 75) reports slang,
names and borrowed words as unknown, because CMUdict and the Spanish rules
don't know them. The user chose Claude as the source for those words, behind
the same port, with answers kept per project so a word is asked once.

## Decision

- **The port answers a batch of words.** `StressBatch` takes every word of a
  check at once. `askedOneByOne` lifts a word-by-word source into it, and
  `thenAskingTheRest` asks a later source only for the words the earlier ones
  left unknown, once, and not at all when none are left. Claude is the later
  source, so it is asked at most once per check and only for unknown words.
- **A separate, small request, not the chat's own turn.** The adapter sends its
  own short system text and the words, with no tools and no conversation, on
  the chat's provider, and reads one JSON object of stress digits. Its tokens
  are counted in the chat's spent line. Anything it can't read is unknown.
- **Answers are kept in the project file, apart from the dictionaries.**
  saw-core keeps them by language and word, as digits, outside undo (a check is
  no step to undo), capped at 5,000 words. An unreadable entry is dropped when
  the file opens. Only answers Claude gave are kept; a word it couldn't tell is
  asked again next time.
- **Without Claude the check still runs.** With no API key, offline or on any
  failure, Claude's words stay unknown, and words already kept are still
  answered from the project.
