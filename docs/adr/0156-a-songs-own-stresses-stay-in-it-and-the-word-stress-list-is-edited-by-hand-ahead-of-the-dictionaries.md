# 156. A song's own stresses stay in it, and the word stress list is edited by hand, ahead of the dictionaries

## Context

Bugs 337 and 338, decided by the user on 2026-12-19. ADR 84 moved the word stresses an older song's file holds (ticket 10's `word_stresses`) into SAW's one shared list on every open. A song from someone else did the same, without asking: up to 5,000 made-up words could fill the list, after which none of Claude's answers was kept, and the sender's stresses were used in every song. The user chose that a song's own stresses stay with that song and are used only for it, and that only Claude's answers join the shared list. The user also asked to edit the list by hand in Settings: change a word's stress, remove a word, clear a language, add a word Claude never answered, and have later lyric checks in every song use the changes.

## Decision

This amends ADR 84's move and its order of trust.

- **A song's stresses are its own.** The project file's `word_stresses` is read entry by entry as before, kept with the song, and saved back unchanged. Nothing moves them, so open, revert, a safety copy brought back and new lose none. The field and its format are the same, so no file version changes: an older file opens as it did, and an older SAW reads a newer file.
- **The order a check trusts** is: the user's stress marks and chosen ways in the song (ADR 83, 115), then the shared word stress list, then the dictionaries (CMUdict, the Spanish rules), then the song's own stresses, then Claude, whose answers join the list. A check repeated after a stress mark changes uses the same order beneath the marks, after the earlier check's own answers. The list moved ahead of the dictionaries so that a word added or changed by hand is what every later check uses, as the user asked; Claude only answered words no dictionary knows, so its answers judge as before. The song's own stresses keep the weight they had in the list before (after the dictionaries), and a hand edit of the list wins over them.
- **Hand edits go through one command**, `change_word_stresses(language, change)`, with `set`, `remove` or `clear`. saw-core decides the change and checks what is typed (`WordStresses::changed`, `with_word_set`, `without_word`, `without_language`): one lowercase word of 1 to 48 letters, digits or apostrophes; a stress of 1 to 16 digits of 0, 1 and 2; a language of two or three lowercase letters; no new word past 5,000. A change that would make the file larger than SAW reads is refused, where Claude's own keep leaves the list as it is. Each refusal says why. The page checks the same before sending, lowercasing and trimming what is typed, and shows any refusal as "Not changed: …". Both sides' tests read one list of refusals, `crates/saw-core/tests/word_stress_refusals.json`, so their words stay the same.
- **A hand change overwrites a word's stress**; Claude's answers never do (ADR 84), so a word set by hand keeps its stress.
- **Settings has a Word Stresses pane**, after Claude's Memory: one list per language SAW checks (English, Spanish), each word's stress in the plain words Lyrics uses ("weak · STRONG · weak"), Change, Remove, a row to add a word, and Clear … List…, which asks first with the keyboard on Cancel (ADR 110's rule).

## Consequences

- A sent song cannot fill the shared list or change how words are judged in other songs.
- A word set by hand in the list beats the dictionary in every song; a word a song's file holds from someone else does not.
- A word an older song moved into the list before this change, and that the dictionary also knows, now beats the dictionary. Such a word is visible in Settings and can be removed.
- Claude cannot change the list itself, other than by answering: a tool would add to what SAW sends with every request, which this change was not to grow.
