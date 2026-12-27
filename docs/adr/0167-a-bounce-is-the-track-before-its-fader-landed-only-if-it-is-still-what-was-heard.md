# 167. A bounce is the track before its fader, landed only if the track still sounds as it did

## Context

Export ticket 20: Bounce to Audio renders a track to a new audio track under it and mutes the original, in one undo step, so the song sounds the same. The render runs on a thread while the user keeps working, so the song may change before it lands. Three things had to be settled: what the file holds, what happens when the song changed meanwhile, and why the bounce of an instrument track did not sound like it.

## Decision

- **The file is the track before its fader.** `Project::track_bounced` is the track alone (`track_alone`), then `before_its_fader`: unmuted, unsoloed, volume at rest, pan centred, no sends, output to the master, no volume or pan curves. Its instrument or clips and its effects, with their curves, are in it. Volume, pan, sends, bus, colour, curves, mute and solo are copied to the new track (`Track::bounced_from`), effects are not.
- **The master is open for a bounce.** `MasterBus::opened` skips the limiter and the clamp to full scale, keeping only the guard against a non-number. The file is 32-bit float (`WavFileWriter::create_float`), so a hot track is kept past full scale exactly and its fader brings it back down as before.
- **It runs to the track's ring-out** (as a stem does, up to 4 s), and a latent effect's delay is already worked ahead (ADR 49), so the clip sits in time from bar 1.
- **It lands only if what the track plays is unchanged.** `Project::bounce_source` (the source) holds the track before its fader with blank name, colour and fold, its placed clips, the tempo, time signature and length. It is taken when the bounce starts and again when it lands; if the two differ, nothing is added and the file is removed, with words saying so. A change to the mix (volume, pan, mute, sends, bus, name, curves of the mix, another track) is not in the source and is carried: the copied settings are read when it lands. A deleted track or a closed song lands nothing.
- **A bounced instrument keeps its pan law.** The engine pans a track that plays audio with the balance law and an instrument with constant power. A bounce of an instrument would sit 3 dB off at a hard pan. `Track::pans_as_an_instrument` is saved (only when set) and set on a bounce of an instrument or of such a bounce; `pan_law_of` gives it constant power.
- **One render at a time.** A bounce takes the export's lock (`ExportUnderWay`): no export while it renders, and no second bounce.

Considered and not taken:
- **After the fader, with the new track at rest.** Simpler to copy, but a volume or pan curve, a send and its bus would be baked in, and the user could no longer mix the bounce as they mixed the track.
- **Landing whatever happened meanwhile.** The new track would play the old part while its original, now muted, held the new one: an edit lost.
- **Refusing every edit meanwhile.** The user was told they could keep working; a fader move should not throw away a minute's render.

## Consequences

- The song renders the same, after a bounce, up to 3 ms before its end; past the end an audio clip is not heard, so a bounce's ring-out is cut (bug 656), and a bounce sounding from frame 0 fades in over 3 ms (bug 657).
- A bounce file is twice as large as a 24-bit one would be (about 23 MB a minute).
- `pans_as_an_instrument` is in a saved song only on such a track; older SAWs ignore it and pan the bounce with the balance law.
- An undo removes the track and unmutes the original; the file stays in the project's `audio/` folder, as an imported file does.
