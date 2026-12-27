# 175. Playback rings out past the song's end as the export does, and a latent track fades when heard

## Context

With looping off, playback that reached the song's end released every voice and stopped the transport, and the stop's 20 ms fade then cut what the release left: a synth's release, a cymbal, a drum's decay (bug 668). The Song WAV export releases the same voices at the end and lets them ring until the render falls silent. So past the end, playback and the export sounded different.

## Decision

- **The end releases, the transport stops, the fade stays.** Reaching the song's end with looping off releases every voice and stops the transport as before (it reads stopped at once, and Play next starts from where play started), but the transport's fade does not fall: what was released rings on at full, as in the export, until every one of SAW's own sources (its synths, bass, drum kit and audio readings, worked-ahead ones included) is silent. Then the transport goes back to where play started, as it did 20 ms after the end before. Effects ring on as always.
- **The playhead waits at the end.** While the song rings out the position holds at the song's end: nothing new starts, the mix and the effects' curves stay as they are there, and the page's playhead stays at the end until it goes back.
- **What the user does during the ring-out:**
  - Stop fades it out over 20 ms, as Stop does while playing.
  - Play starts at once from where play started. The releases ring on under the new start, as they do over the start of the next time round when looping. A bounce's ring-out still fades out over 3 ms (ADR 171).
  - Record, or a count-in, starts from where play started, as Play does: the transport moves there before the take is begun, so its notes are stamped from there.
  - A seek moves the playhead there and lets the releases ring on; once silent the transport stays there.
  - A load keeps what sounds and moves it to the new song, and starts nothing under the waiting playhead, so a song made longer does not sound its notes there while stopped.
- **A bounce's ring-out through a latent effect** (bug 669): at a pass's end at the song's end, each latent chain's worked-ahead set hands its ringing readings to the ring-out player too (ADR 171), as the shared sources do. The reading goes on from where it was, a latency ahead, into its track's strip, so the chain's delay keeps it in line. This holds in playback, round a loop over the whole song and in exports.
- **The transport's fade is a value** (`TransportFade`): Play and Stop set where it heads; the end and the ring-out's silence set it directly.
- **A worked-ahead set takes the fade of when it is heard** (bug 632). A latent track (or one through a latent bus) is worked out its lead ahead (ADR 49) and was scaled by the fade of now, so it faded in and out a lead later than the rest. It is now scaled by the fade as it will be when heard (`TransportFade::heard_after_a_lead`). So that is known ahead, Stop's turn, and a Play's while the fade still sounds, take effect after the longest lead of any worked-ahead set: every track starts fading out that much later, together. A Play from silence turns at once: nothing is sounding to be out of line, and a worked-ahead set led by up to 10 ms starts at the level the other tracks have when it is heard. With no latent chain the lead is 0 and the fade is as before.
- **Stop waits at most 10 ms** (bug 692). The turn waits for the longest lead, but never more than 10 ms, so Stop answers within 10 ms and the 20 ms fade whatever an effect reports. A worked-ahead set led by more than that is scaled by the fade as it will be 10 ms on: what its chain's delay already holds plays out at full, then it fades over 20 ms with no step, its lead less 10 ms after the rest. At a Play from silence such a set starts at the level the fade has 10 ms in and rises to full, after the others are at full. Ordinary look-ahead (a few ms) stays in line.

Considered and not taken:
- **Running the position on past the end, as the export does**: the page would show the playhead running past the song for as long as the ring-out lasts.
- **Going back to the start at once and ringing on there**: the mix and the effects' curves would jump to the start's while the end rings out.
- **Fading each strip where it is heard, after its effects** (bug 692): Stop would cut what the effects ring on with, a reverb's or an echo's tail.
- **Cutting a strip led by more than 10 ms in line with the rest** (bug 692): what its delay already holds was scaled before Stop, so its level would step: a click.
- **Handing the sounding voices to a set of sources outside the fade**, as a bounce's ring-out is (ADR 171): it would need a second synth, bass and kit and a way to move voices between them, for the same sound.

## Consequences

- Past the end, playback sounds as the export within a 24-bit step.
- With a latent effect anywhere in the song, Stop's 20 ms fade starts up to the longest latency later, at most 10 ms (bug 692). A track through an effect that reports more fades out after the rest by its latency less 10 ms, intact. A Play pressed within the wait of a Stop calls the Stop off; a latent track then steps back up to full from where its fade had reached, at most 10 ms into it.
- After the end, SAW counts the song as sounding until the ring-out is silent: a Play then glides the mix into place instead of setting it, as within 20 ms of a stop.
- A ring-out has no cap of its own; SAW's own sources always fall silent, and Stop fades one out. A plugin instrument rings on outside the fade as before.
