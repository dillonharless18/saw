# 206. The repo tracks no recording of a person: tests make their sounds

## Context

Bug 756. The repo is public. Eight test files were recordings of a person: a hummed "Twinkle, Twinkle" and a sung take (`hum.rs`, since 8a3ca0b5) and six kept beatbox clips laid out as SAW's store keeps them (`beatbox.rs`, since e1972f86). Text derived from them (the sung take's heard notes, the kept file's numbers) holds notes and numbers, not sound.

## Decision

- **Tests make the sounds they hear, when they run.** `tests/all/made_voice.rs` sings notes as a harmonic tone; `tests/all/made_beatbox.rs` makes each kept clip from a few lines (a decaying two-sine pop for the lip kick, twice-differenced noise for the closed hat, band-limited noise for the "psh", two ringing sines for the tonal "k", noise over a body and two rings for the snare, and a 4 ms raised-cosine tick at the real empty clip's measured peak, -52 dBFS, for the empty clip). No settings were searched for: each was chosen by reasoning about what the test needs, then checked.
- **The made hum puts the real hum's demands on the hearing**, measured on the real hum before it left: re-articulations that dip 1.5 to 2 dB raw and 2 to 4 dB weighted to the ear, a vibrato whose raw level swings over 2 dB while its weighted level swings under the 2 dB the hearing cuts at, a low tonic (MIDI 45.5), scoops into notes, one long scoop (4 semitones over 250 ms) and slides between legato notes. Its own tests check these numbers, so a change to the made hum cannot quietly drop them. The low harmonics (the first two, nearly equal in the real hum) carry the wobble; the upper ones carry the re-articulation.
- **The made sung take sings the real take's heard notes** (`saw-core/tests/fixtures/heard-notes-test-sung.txt`, notes of 200 ms or more at MIDI 40 or above), each started afresh on a consonant burst, brighter than the hum.
- **Real takes stay on the Mac only**, in `crates/saw-engine/tests/real-takes/`, which git ignores, laid out as before (`test-hum.wav`, `test-sung.wav`, `test-beatbox.wav`, `test-pencil.wav`, `users-taught-sounds-2026-12-15/taught-sounds/…`). Each test that heard a real take still runs on it when it is there, and otherwise says it skipped. The suite passes without it.
- **A check keeps it so.** `npm run lint:rules` runs `scripts/sound-files-tracked.mjs` after ast-grep: it fails, naming the file and why, if git tracks a file that is a sound by its name's ending or its first bytes (WAV, AIFF, FLAC, Ogg, MP3, Core Audio, MPEG-4, Sun audio, raw PCM endings) outside the allow-list. It checks its own examples first, as ast-grep does. The allow-list names the four files in `crates/saw-engine/tests/golden/` one by one, sound SAW's engine rendered and the golden tests render again, so a take renamed into that folder is still caught. Raw samples with no header and an ending not on the list cannot be told from other data; that gap is known.

Considered and not taken:
- **Fitting made sounds to the real clips by a search.** A first try fitted synth settings to each clip's measured description; it was dropped as far more machinery than a test needs (and its first run held memory without bound). Hand-made sounds whose descriptions land where the tests need them do the same job.
- **Keeping each real clip's spectrum or level contour as numbers to rebuild it from.** Close enough to rebuild the sound, which is what is being removed.

## Consequences

- Tests that matched notes of the real hum to 90% now match every note of the made hum and no other; tests that checked how each kept clip was guessed now check the made clips, which are guessed as the real ones were (kick clear, closed hat clear, snare clear, two unclear snares).
- What a made sound cannot carry, a phrase at natural speed by a real voice, is tested only on a Mac that holds the real takes.
- Removing the recordings from the history is a separate step.
