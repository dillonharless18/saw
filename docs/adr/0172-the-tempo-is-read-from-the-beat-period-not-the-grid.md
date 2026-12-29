# 172. The tempo is read from the beat period, not fitted to the beat grid

## Context

Bug 653. `saw_engine::rhythm` found the beat period from the onset curve's autocorrelation (ADR 166), laid a beat grid along it by dynamic programming, then fitted the tempo to the grid: the slope of beat times against beat counts, so the tempo would be finer than one 2 ms lag. The chain has nothing after its end to pull it back on the beat, so on a short loop with a loud off-beat near the end it bends toward that hit: a 6 s loop of swung 8ths at 70 bpm, whose kick lands on the swung 3-and, got beats at 0, 1, 2, 3, 4, 5, then 5.84 and 6.68 in place of 6 and 7. Both gaps of about 0.84 of a period pass the steady-gap trim (0.8 to 1.25), and with eight beats the fit took the bend as a tempo 4% faster. Over 16 s the same bend weighs less. The period itself was right.

## Decision

- **The tempo is the period.** The bpm is 60 over the beat period, the autocorrelation peak refined by a parabola through its neighbours and chosen among its metrical neighbours and octaves as ADR 166 says. The grid no longer sets the tempo; it places the beats and is what swing is read against.
- The parabola gives the finer-than-a-lag reading the grid fit was for: every groove of the table, over 6 s and 16 s, reads within 0.05% of its played tempo or of the half or double it reads; a click track at 127.5 still reads within 0.3 bpm.
- No tolerance is added, and none of the engine's constants change. The tests' share for a right reading goes from 2% to 1%.

## Consequences

- Seven grooves the table does not hold (swung 8ths at 60% and 75%, funk 16ths, one drop, a waltz, rock with kicks on 2-a and 4-a, swung 8ths played late and unevenly), at tempos between the table's steps, over at least 4 to 10 s (a render runs to the bar after), read within 1% of a simple ratio of their tempo (`tests/all/tempo_of_grooves.rs`); before, they read up to 8% off. The test accepts ⅘, ¾ and the like on purpose: it checks precision, and the meter's misreads are bug 672. Since ADR 176 the test asks for the tempo, its half or its double, save for the groove played late and unevenly; since ADR 188, for that groove too.
- A recording whose tempo drifts is unmeasured: it reads at the autocorrelation's peak over the whole of it, where the grid fit read the slope of its beats.
- The grid of a short loop can still bend toward a loud off-beat at its end (bug 671): the beats drum habits and swing read there are off, though the tempo is not. ADR 176 ends the chain on its own grid.
- Some grooves still read at a ratio the card does not offer, such as ⅘ (bug 672); those are the period's choice, not its precision. ADR 176 lets the beat compete with them.
