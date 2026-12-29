# 185. A hit's accent stays the rise of its amplitude, even over a hit still ringing

## Context

Bug 702. `saw_engine::rhythm` reads a hit's accent, in each of four bands, as its amplitude now less the loudest amplitude 6 to 26 ms before, each floored at the quiet level. Levels are RMS, and a new hit and the tail of an earlier one add in power, not in amplitude, so a hit struck while another still rings reads less than its own strength: a noise burst struck 150 ms into another that rings with a 0.2 s decay reads 0.67 of the first one's accent, and in pushed rock at 101.3 bpm the downbeat after the 4-a kick reads 0.136 against the song's first downbeat's 0.308. Counting the accent as the power that is new, `sqrt(now² − before²)`, reads such a hit at its own strength (1.01 of the first burst).

Measured by the census of 16 grooves × 23 tempos (70 to 180 bpm) × 5 lengths (4 to 16 s) that ADR 176 introduced, as half or double / off the card / grid off the beat, summed over all grooves:

| accent | half or double | off the card | off the beat | rock and busy rock at 80 |
|---|---|---|---|---|
| amplitude's rise (kept) | 284 | 17 | 100 | 160 over 4, 6 s; 80 over 8, 10, 16 s |
| power that is new, floor in power | 267 | 6 | 70 | 160 at every length |
| power that is new over the tail, floor in amplitude | 283 | 20 | 85 | 160 at nearly every length; over 16 s a tie within 0.2% |
| amplitude's rise, floor in power | 278 | 8 | 100 | as kept |

## Decision

- **The accent stays the rise of amplitude.** Rock and busy rock at 80 bpm must go on reading 80 wherever they do now, and both accents tried that credit a hit over a tail read them at 160 (the one over the tail alone ties within 0.2% over 16 s). Any accent that credits it fully must: the lift is larger than the margin, as below.
- **What tips them is the tail itself, not a constant.** In rock at 80 bpm over 16 s, crediting the power over the tail alone lifts the downbeat kick over the 3-and kick (boom band, +18%), the 1-and hat over the downbeat kick and the 4 snare over the 3-and kick (quick band, +40% and +19%). That raises the autocorrelation at the eighth note against the beat's by 3 to 8%. The octave step weighs the beat (80) and the eighth (160) by the preference around 120 bpm, which favours 160 by 19%; with the rise of amplitude the beat outweighs that, for rock and busy rock, by 0.9 and 0.6% over 8 s, 2.2 and 1.9% over 10 s and 3.5 and 3.1% over 16 s, and over 4 and 6 s already loses by 1.9 and 2.1%. With the power that is new, 160 wins by 2.8 to 10%.
- **No general rule in the octave step brought rock at 80 back.** Each was counted over the whole census with the power that is new:
  - the beat's correlation plus half its double's (the duple support of Ellis's tempo period strength): 438 / 6 / 158, rock's grid off the beat 15 times, funk 16ths 25, swung 8ths at 75% 20;
  - a wider preference, 1 or 1.4 octaves in place of 0.7: 307 / 35 / 79 and 351 / 114 / 87, one drop off the card 24 and 25 times;
  - a preference centred on 109 bpm, where 80 and 160 weigh less unevenly: 355 / 14 / 78 (the rise of amplitude with the same centre: 341 / 37 / 110).
- **Near-ties are common, not rock's alone.** With the rise of amplitude, 123 of the census's 1,840 readings are decided by the octave step within 2%, 151 within 5%; with the power that is new, 125 and 159.
- **What published measures do.** Onset and accent curves in the literature take a half-wave rectified difference of a compressed level, logarithmic or μ-law, per band or per bin: Bello, Daudet, Abdallah, Duxbury, Davies and Sandler, *A Tutorial on Onset Detection in Music Signals*, IEEE Transactions on Speech and Audio Processing 13(5), 2005 (https://doi.org/10.1109/TSA.2005.851998); Ellis, *Beat Tracking by Dynamic Programming*, Journal of New Music Research 36(1), 2007 (https://doi.org/10.1080/09298210701653344); Klapuri, Eronen and Astola, *Analysis of the Meter of Acoustic Musical Signals*, IEEE Transactions on Speech and Audio Processing 14(1), 2006 (https://typeset.io/pdf/analysis-of-the-meter-of-acoustic-musical-signals-3qx0e42ofi.pdf). A compressed difference credits a hit over a tail less than SAW's amplitude difference does, not more. Where the literature turns to ringing sounds it is to stop a steady tail from reading as new hits, by predicting the tail (the complex-domain measures the tutorial reviews) or by comparing with a maximum over neighbouring frequency bins some frames back (Böck and Widmer, *Maximum Filter Vibrato Suppression for Onset Detection*, DAFx 2013, https://dafx.de/paper-archive/details/0oee-99Z88WL7pSo749gcA), where `loudest_recently` takes a maximum over time within one band; none of them weighs a hit over a tail at its own strength. Ellis's tracker leaves the octave between a beat and its half or double to a tempo preference around 120 bpm, as here; his duple support is the one tried above.

## Consequences

- Bug 702 stays open, pinned by `known_bug_702_a_hit_struck_while_another_still_rings_reads_well_under_its_own_accent` in `rhythm.rs`. Taking it means first making the octave step tell rock's beat from its eighths on something other than the preference, which a later ADR would decide.
- Most of what the power that is new gained off the card came from the floor, not the tail (17 → 8 of its 17 → 6; its gains off the beat came from the tail): a soft hit after silence loses the quiet level from its amplitude, up to a third of a hat's accent, where in power it loses a twentieth. The floor in power alone keeps rock at 80 and reads the late, uneven swing at its tempo (bug 672), at the cost of one waltz reading: bug 714.
- Bugs 672 and 683 are as they were.
- Amended by ADR 188: bug 714 was taken, so the quiet level now comes off in power (the last row of the table above). The rise over the level before is still in amplitude, as decided here. Bug 672 is fixed by it; 683 is as it was.
