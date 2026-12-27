# 172. The tempo is read from the beat period, not fitted to the beat grid

## Context

Bug 653. `saw_engine::rhythm` found the beat period from the onset curve's autocorrelation (ADR 166), laid a beat grid along it by dynamic programming, then fitted the tempo to the grid: the slope of beat times against beat counts, so the tempo would be finer than one 2 ms lag. The chain has nothing after its end to pull it back on the beat, so on a short loop with a loud off-beat near the end it bends toward that hit: a 6 s loop of swung 8ths at 70 bpm, whose kick lands on the swung 3-and, got beats at 0, 1, 2, 3, 4, 5, then 5.84 and 6.68 in place of 6 and 7. Both gaps of about 0.84 of a period pass the steady-gap trim (0.8 to 1.25), and with eight beats the fit took the bend as a tempo 4% faster. Over 16 s the same bend weighs less. The period itself was right.

## Decision

- **The tempo is the period.** The bpm is 60 over the beat period, the autocorrelation peak refined by a parabola through its neighbours and chosen among its metrical neighbours and octaves as ADR 166 says. The grid no longer sets the tempo; it places the beats and is what swing is read against.
- The parabola gives the finer-than-a-lag reading the grid fit was for: every groove of the table, over 6 s and 16 s, reads within 0.05% of the tempo it reads; a click track at 127.5 still reads within 0.3 bpm.
- No tolerance is added, and none of the table's constants change.

## Consequences

- Short loops of swung 8ths, swung 8ths at 60% and 75%, funk 16ths and rock with kicks on 2-a and 4-a, at tempos between the table's steps, over 4 to 10 s, read within 1% of their tempo or of the simple ratio of it they read (`tests/all/tempo_of_grooves.rs`); before, they read up to 8% off.
- A recording whose tempo drifts reads at the period the autocorrelation finds over the whole of it, about its average tempo, as the grid fit did.
- The grid of a short loop can still bend toward a loud off-beat at its end (bug 671): the beats drum habits and swing read there are off, though the tempo is not.
- Some grooves still read at a ratio the card does not offer, such as ⅘ (bug 672); those are the period's choice, not its precision.
