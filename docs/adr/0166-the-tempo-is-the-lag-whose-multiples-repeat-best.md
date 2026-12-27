# 166. The tempo is the lag whose multiples repeat best, then the octave nearest 120

## Context

Bugs 343 and 344. `saw_engine::rhythm` (clip-to-midi 11) took the tempo as the lag whose autocorrelation of the onset curve, weighted toward 120 bpm, was highest. In a rock groove with no hit on every beat (kick on 1 and 3-and, snare on 2 and 4), a lag of 1½ beats lines up as many hits as one beat, so from about 125 bpm the weight toward 120 tipped it to two thirds of the tempo; one more kick on 2-a made ¾ of a beat line up too (four thirds). Set the Tone offers only the half and the double as other tempos, so neither could be picked from its card. Separately, the beat chain could end on a loud off-beat hit after its last beat, 0.75 of a beat on (344).

## Decision

- **Three steps for the tempo.** (1) The likeliest lag, as before: the autocorrelation peak weighted toward 120 bpm. (2) Its metrical neighbours, the autocorrelation peaks near ⅔, ¾, 4⁄3 and 3⁄2 of it, compete with it on *periodicity*: the sum of the autocorrelation at the lag's first eight multiples. A true beat repeats at the half bar, the bar and two bars; 1½ beats or ¾ of a beat meet the bar only every third or fourth time. The likeliest lag keeps a tie. (3) The winner, its half and its double compete on the autocorrelation weighted toward 120 bpm, so the octave is chosen as before.
- Step 2's four ratios are superseded by ADR 176: every autocorrelation peak from ⅔ to 3⁄2 of the likeliest lag competes.
- **No weight toward 120 in step 2.** With it, the neighbour nearer 120 still won at the fast end (swung 8ths at 160 read 120).
- **The chain's ends are trimmed by their gaps** as well as by their strength: an end beat whose gap to the next stray outside 0.8 to 1.25 of the period is dropped, at either end, until one does not; the bounds, 0.8 to 1.25 inclusive, are drum habits' steady gap.
- **Method source.** Summing the autocorrelation at a lag's multiples is the metrical comb of published beat trackers, among them Davies and Plumbley, "Context-dependent beat tracking of musical audio" (IEEE TASLP 15(3), 2007) and Ellis, "Beat tracking by dynamic programming" (JNMR 36(1), 2007), whose beat chain SAW's already follows. SAW takes the idea, not code, and an algorithm described in a paper carries no licence. No patent search was made: whether a patent covers summing autocorrelation at a lag's multiples is unchecked.

## Consequences

- Short loops: over 6 s no rock groove reads ⅔, ¾, 4⁄3 or 3⁄2 of its tempo, held by a test. A short swung loop still reads a few bpm fast, as on main (bug 653). Superseded by ADR 172: the tempo is read from the period, and each groove's test reads it over 6 s as well, which holds the short rock loop.
- Nine grooves played by SAW's own drum kit (rock, rock with a kick on 2-a, straight 8ths, swung 8ths, half-time, four on the floor, sparse kick, triplet shuffle, 6/8) read their played tempo or its half or double at every 5 bpm from 70 to 180 (`tests/all/tempo_of_grooves.rs`). 6/8 reads its dotted quarter, and the shuffle its beat, never a straight beat.
- Some still read at half or double: half-time above 130 and below 85, straight 8ths, the shuffle and 6/8 from 160, four on the floor from 170, the rock grooves at 70 and 75. Those are the readings the card's other tempos are for.
- Steps 2 and 3 cost about 215 more full-length correlations (5 lags × 8 multiples × 5 searched, and the octave's), against the 625-lag sweep; the beat chain dominates. 180 s of rock read in about the same time as before (test build, median of five: 354 ms before, 312 ms after). Since ADR 176 every peak in the span competes, a dozen at most, at the same cost as measured.
- The chain's end is placed on its own grid by ADR 176, before these trims.
- An off-beat end beat is dropped even when loud; a song whose last hits drift from the tempo loses its last beat or two from the grid.
