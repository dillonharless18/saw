# 188. A soft hit's accent takes the quiet level off in power

## Context

Bug 714. `saw_engine::rhythm` reads a hit's accent, in each of four bands, as the rise of its amplitude over the loudest amplitude 6 to 26 ms before, both floored at the quiet level (30 dB under the loudest level or 10 dB over the floor, whichever is higher, and never under −50 dBFS). Subtracting the floored amplitudes takes the quiet level's amplitude off every hit after silence: about 3% of a full kick's accent, but nearly a third of a hat's 20 dB softer (a burst at a tenth of another's amplitude read 0.073 of its accent). Soft hits weighed less against loud ones than their levels say, in the curve both the tempo and the beat grid are read from. Levels are RMS, so a hit and the quiet level under it add in power, not in amplitude.

## Decision

- **The quiet level comes off in power.** A level's amplitude over the quiet level is `sqrt(max(0, a² − q²))`, where `a` is its amplitude floored at the quiet level and `q` the quiet level's; the accent is that of the level now less that of the loudest level before. The burst at a tenth now reads 0.1 of the louder one's accent, to within 5%.
- **The accent stays the rise of amplitude over a ringing hit** (ADR 185): the level before is still subtracted in amplitude, so rock and busy rock at 80 bpm read as they did.
- **`rises`, which swing is read from, is unchanged**: it subtracts decibels, where a hit after silence reads its full height over the quiet level. How a beatbox take's hits are found and heard (`beatbox.rs`) is unchanged.
- **The waltz reading this costs is left.** At 170 bpm over 4 s the waltz read 85 (half) and now reads 113.3 (⅔). The likeliest lag was already a coin flip between the beat and two beats: 170 won by 0.12% before, 85 wins by 0.44% now. Lifting the soft snares and hats raises both lags' correlation alike, by about a fifth; which hits move the last half percent between them was not isolated. With a hit on every beat, one and two beats correlate alike, and the preference around 120 bpm weighs 85 and 170 within 1%. Two beats is no level of 3/4, so from it the metrical step (ADR 176) and the octave step reach only 1.5 beats or the bar's octaves. Taking each lag's periodicity as the mean over the multiples the loop holds, in place of the sum of eight, was tried: the census is unchanged and the waltz still reads 113.3, through the bar and its half. No rule kept; a margin for this reading would be fitted to it.

## Consequences

The census of 16 grooves × 23 tempos × 5 lengths (ADR 176), half or double / off the card / grid off the beat, goes from 284 / 17 / 100 to 278 / 8 / 100:

- swung 8ths played late and unevenly off the card 9 → 0: bug 672's last readings, including ¾ of 158.9 over 4 s, which `known_bug_672_…` pinned. It is now an ordinary test, the grooves' tests no longer exempt it, and a test reads the groove at 125, 145 and 150 over 6 to 16 s, where it read ¾;
- one drop off the card 1 → 0 (180 over 16 s reads 90, its half, where it read 45), half or double 13 → 14; half-time half or double 65 → 60 (135 at every length); pushed rock half or double 76 → 75;
- the waltz off the card 7 → 8, half or double 6 → 5, as above;
- rock and busy rock at 80 read as they did: 160 over 4 and 6 s, 80 over 8, 10 and 16 s, with the octave step's margins within 0.5% of before (as leg 702 measured them for ADR 185); a test now holds the 80s, and holds the shorter loops on the card. No grid moves off the beat. Other readings move by under 1 bpm.

Bug 702 stays as ADR 185 left it, pinned by `known_bug_702_…`.
