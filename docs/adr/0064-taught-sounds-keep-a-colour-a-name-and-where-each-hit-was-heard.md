# 64. Taught sounds keep a colour, a name and where each hit was heard

## Context

The teaching screen shows what you taught as a drum track, a kit and stacks (beatbox plan B12). Each sound needs a colour that stays its own while sounds come and go, a name you can change, and each hit's place in the phrase it came from, so the track can draw the phrases again after SAW restarts.

## Decision

- The taught sounds file goes to version 3. Each sound keeps `colour` (an index into the screen's ten colours, the lowest no other sound has when it is taught or split off) and `name` (none means the screen names it by its pad and colour). Each example keeps the `phrase` it was heard in and its `seconds` into it.
- A version 2 file reads with colours given in id order and every example heard nowhere; the screen lays those out evenly before the timed phrases. Nothing is rewritten on reading; the next change writes version 3. An older SAW refuses a version 3 file in words (as ADR 62).
- A phrase's number is one past the highest heard, so nothing counts phrases apart from the examples.
- A new phrase's heard sounds join the taught sound they are like (within the grouping distance); teaching one drum joins that drum's sound it is like. Record More is gone.
- Splitting a hit off moves its clip to the new sound's folder (`keep_split`); a sound's examples and its clips stay in the same order, so a hit's clip is the one in its place (`clip_of`).

## Consequences

- The file grows by two small numbers per example.
- A sound described again from its clips (ADR 62) whose clip gave no hit drops that example; its later clips then sit one place off its examples, and playing such a hit plays its neighbour's clip. Only files from before version 2 can do this.
