# 171. A bounce rings on past the song's end and starts unfaded

## Context

A bounce (ADR 167) holds its track from the song's first frame to the end of its ring-out. Every audio clip was cut at the song's end and faded in and out over 3 ms at its edges, so a bounce lost its track's ring-out (bug 656) and faded in an attack on the first frame (bug 657). Imported and recorded audio must still stop at the song's end, and a clip that starts or ends abruptly must keep its 3 ms edge fade.

## Decision

- **A render is marked by where its song ended.** `AudioSource::rings_out_from` is the frame of the file at which the song it was rendered from ended; what follows is the track ringing out. `bounce_placed` sets it; an import never has it. It is saved as `rings_out_from` only when set, so older songs open as before, and it travels with the source through a move, trim, split, copy, save and open.
- **It rings on only from inside its ring-out.** `Project::clips_on` still cuts what every clip plays (`heard`) at the song's end, so Claude, the page and a clip's fades see the song as before. Its `rings_out_until` goes on to the clip's own end for a clip of a render that starts before the end and whose file, at the end, is at or past `rings_out_from`; the engine reads that far. A fade-out still ends at the song's end, and once it has fallen nothing is heard, ring-out included. So a bounce as placed, or moved earlier, rings on; one moved later, or a song made shorter, cuts music at the end like any audio (MIDI notes past the end are not heard either); a song made longer holds it all. A bounce of a bounce gets its own mark from its own render.
- **No fade-in at a render's first frame.** A reading of a render that starts at its file's first frame is heard at once: that frame followed silence in the track it was rendered from, wherever the clip now sits. A trimmed or split clip, or a reading started part way (a seek), still rises over 3 ms. The fade at a clip's end is unchanged: a render ends with a silent block or at the 4 s cap.
- **At the song's end the ring-out is handed over, not released.** When a pass ends at the song's end (stopping, running on in an export, or looping back round the whole song), a held reading of a render with audio left in its clip is moved to a sample player of its own (`ringing_past_the_end`), and every other voice is released as before. That player is outside the play fade and the reset once playback has stopped, so the ring-out sounds after playback stops, and over the start of the next time round, as the track's own effect tails do. Play and seek let it go over 3 ms. Moving a reading allocates, locks and frees nothing.

Considered and not taken:
- **A plain "is a render" flag**, heard to its end whatever happens: a bounce moved later, or a song made shorter, would play music past the end that a MIDI track would not.
- **No fade-in for any clip that starts at its file's first frame**: an imported file that starts loud would click.
- **Playback running on past the end until the ring-out ends**: the playhead and the end of a play would move past the song, for every song with a bounce.

## Consequences

- After a bounce the song renders the same from its first frame to the end of its ring-out, in the Song WAV, in stems and in playback, within a 24-bit step (two where a tail and the next time round are summed in another order).
- With looping off, past the end playback lets the original's own release ring as the bounce holds it (bug 668, ADR 175).
- A latent effect put on a bounce's track afterwards leaves its ring-out as it was (bug 669, ADR 175).
- A bounce split exactly at the song's end loses its ring-out: the part after the split starts at the end, and a clip starting there is not heard.
- For as long as a ring-out sounds after a stop, SAW counts something as sounding: a Play then glides the mix into place instead of setting it.
- A ring-out longer than the 4 s render cap is cut in the bounce where the track's effects rang on.
