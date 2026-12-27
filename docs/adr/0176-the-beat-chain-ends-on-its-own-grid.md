# 176. The beat chain ends on its own grid

## Context

Bug 671. `saw_engine::rhythm` lays its beat grid by a dynamic-programming chain (ADR 166) and backtracked it from the frame of highest cumulative score. A frame's score is its onset plus the best score carried to it from a beat behind it, so it grows with every beat: a chain that reaches one more hit after the end beats one that stops on the beat, even through squeezed gaps. Swung 8ths whose kick lands on the swung 3-and ended …, 5.84, 6.68 (in beats) in place of 6, 7, at every length, 4 to 16 s; funk 16ths bent their last four beats, rock with a kick on 2-a its last two or three at some tempos. The squeezed gaps, about 0.84 of a period, pass the steady-gap trim. Since ADR 172 the tempo no longer comes from the grid, but drum habits place hits against it and swing is read against it.

## Decision

- **The chain ends on its own grid.** The chain is laid as before. Its grid is the period from the onset curve with the phase of its last 16 beats: the median of their offsets from a period's multiples, measured from the middle one of them. The last beat is the frame of highest cumulative score among frames within 0.1 of a period of that grid, and the chain is backtracked from it. A frame's score looks only backward, so the path into an on-grid end is the steady one. With no such frame the free chain stands.
- **The last 16 beats, not the whole chain**, so a recording whose tempo drifts, or a period a fraction of a percent off, is judged near its end: the grid is carried at most 8 beats.
- **0.1 of a period.** Any bound from 0.1 to 0.2 gives the same grids on every groove measured; 0.05 loses beats of the groove played 12 to 36 ticks late. The bend this rule refuses is 0.16 of a period or more.
- The strength trim and the steady-gap trim are unchanged: an on-grid end beat weaker than half the chain's median is still dropped.

## Consequences

- A census of 16 grooves (the table's nine and seven others) at every 5 bpm from 70 to 180, over 4, 6, 8, 10 and 16 s: the table's readings with a beat more than 0.1 beat off the played grid go from 24, 26, 24, 23, 26 (of 207 at each length) to none; the others' from 67, 61, 59, 57, 56 (of 161) to 12, 11, 11, 11, 11, all of them rock with kicks on 2-a and 4-a, whose grid is a sixteenth early from its third beat on (bug 683), as before. Each table groove's test checks its beats lie on the played ones, at 6 and 16 s.
- Funk 16ths lose about one beat a reading: the bend squeezed four beats into three. The groove played late and unevenly loses its last one or two beats at some tempos: the on-grid end is a snare just after the loud swung kick, weaker than half the median, so the strength trim drops it where the bent chain ended on the kick.
- 60 s and 180 s examples of rock, swung 8ths, funk 16ths and the late groove keep every beat on the played grid to their last.
- One more backtrace and a pass over the frames: no measurable cost next to the chain.
