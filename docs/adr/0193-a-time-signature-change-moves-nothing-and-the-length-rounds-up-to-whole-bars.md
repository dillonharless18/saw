# 193. A time signature change moves nothing, and the length rounds up to whole bars

## Context

v1-scoping ticket 02, decided by the user on 2026-12-26: one time signature for the whole song, changeable once the song has notes; notes stay where they sound and the bar lines and grid are redrawn round them, as Logic does. The leg was to settle what the song's length and the cycle do when the new bars don't divide the old length, without cutting anything that sounds.

Everything SAW holds in musical time is held in ticks: notes, clip placements and lengths, loops of clips, audio, automation points, the cycle, open and set-aside proposals. Only the song's length is held in bars. Two rules depend on the size of a beat: a cycle and a looping clip each last a beat at least, and the song file refuses one that doesn't.

## Decision

- **`Command::SetTimeSignature`** changes the signature and recounts the length; nothing held in ticks changes. Its inverse, `RestoreTimeSignature`, puts back the signature and the exact length, so Undo gives back the song as it was.
- **The length rounds up** to the fewest whole bars of the new meter that hold the old length (`bars_holding`). The song never gets shorter, so nothing heard is cut; it gets longer by less than one new bar. 8 bars of 4/4 become 11 bars of 3/4; going back gives 9 bars of 4/4, the last silent.
- **The cycle stays on its ticks**, even when it was the whole song: stretching it to the new end would add silence to every pass. It may then start or end inside a bar, as a cycle set by beats can.
- **Refused, nothing changed:** a length past 999 bars, a cycle shorter than a beat of the new meter (6/8 to 3/4 makes the beat an eighth longer), and a looping clip shorter than one (the core's existing check after every step). The refusal says what to lengthen.
- **An open proposal stays open**, as for a tempo or length change; set-aside proposals are kept as they are. Both are in ticks.
- **Claude** sets it through `set_project`'s `time_signature`, applied before length and cycle so their bars count in the new meter, and offered the same signatures as New Project and the toolbar picker. The settings card and the tool result say the bars are counted afresh, since bar numbers earlier in the chat no longer match.
- **The engine, plugins, metronome, count-in and MIDI export** take the meter from the song when it next reaches them, as they already did; nothing else is kept.

Considered and not taken:
- **Round down, or to the nearest bar.** Either can cut notes, audio or the end of a cycle that sounded.
- **Hold the length in ticks, so the song may end inside a bar.** The only way to keep the exact end both ways, but the length is in bars throughout the UI, the file and Claude's text, and named sections (song-sections 02) are about to be built on the same model; a partial last bar is a bigger change than this ticket.
- **Set the open proposal aside.** Its notes sound where they did; a meter change is a setting, like tempo.
- **Lengthen a short cycle or loop to fit.** A refusal changes nothing the user didn't ask for.

## Consequences

- A change and its way back can leave the song up to one bar longer, silent at the end; Undo is exact.
- Anything already placed past the old end (notes kept hidden by an earlier shortening, a loop running past the end) starts to be heard up to the new end, as when the song is lengthened. This is the one way a change of meter changes what is heard, and it reaches only into the added part of the last bar.
- The property test `time_signature_changed::over_many_songs_and_runs_of_signatures_everything_sounds_where_it_did_there_and_back` holds the rules.
- Anything new held in bars must say what it does on a change of meter; anything held in ticks needs nothing.
