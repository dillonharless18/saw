# 175. Playback rings out past the song's end as the export does

## Context

With looping off, playback that reached the song's end released every voice and stopped the transport, and the stop's 20 ms fade then cut what the release left: a synth's release, a cymbal, a drum's decay (bug 668). The Song WAV export releases the same voices at the end and lets them ring until the render falls silent. So past the end, playback and the export sounded different.

## Decision

- **The end releases, the transport stops, the fade stays.** Reaching the song's end with looping off releases every voice and stops the transport as before (it reads stopped at once, and Play next starts from where play started), but the transport's fade does not fall: what was released rings on at full, as in the export, until every one of SAW's own sources (its synths, bass, drum kit and audio readings, worked-ahead ones included) is silent. Then the transport goes back to where play started, as it did 20 ms after the end before. Effects ring on as always.
- **The playhead waits at the end.** While the song rings out the position holds at the song's end: nothing new starts, the mix and the effects' curves stay as they are there, and the page's playhead stays at the end until it goes back.
- **What the user does during the ring-out:**
  - Stop fades it out over 20 ms, as Stop does while playing.
  - Play starts at once from where play started. The releases ring on under the new start, as they do over the start of the next time round when looping. A bounce's ring-out still fades out over 3 ms (ADR 171).
  - A seek moves the playhead there and lets the releases ring on; once silent the transport stays there.
  - A load keeps what sounds and moves it to the new song, and starts nothing under the waiting playhead, so a song made longer does not sound its notes there while stopped.
- **A bounce's ring-out through a latent effect** (bug 669): at a pass's end at the song's end, each latent chain's worked-ahead set hands its ringing readings to the ring-out player too (ADR 171), as the shared sources do. The reading goes on from where it was, a latency ahead, into its track's strip, so the chain's delay keeps it in line. This holds in playback, round a loop over the whole song and in exports.
- **The transport's fade is a value** (`TransportFade`): Play and Stop set where it heads; the end and the ring-out's silence set it directly.

Considered and not taken:
- **Running the position on past the end, as the export does**: the page would show the playhead running past the song for as long as the ring-out lasts.
- **Going back to the start at once and ringing on there**: the mix and the effects' curves would jump to the start's while the end rings out.
- **Handing the sounding voices to a set of sources outside the fade**, as a bounce's ring-out is (ADR 171): it would need a second synth, bass and kit and a way to move voices between them, for the same sound.

## Consequences

- Past the end, playback sounds as the export within a 24-bit step.
- After the end, SAW counts the song as sounding until the ring-out is silent: a Play then glides the mix into place instead of setting it, as within 20 ms of a stop.
- A ring-out has no cap of its own; SAW's own sources always fall silent, and Stop ends one at once. A plugin instrument rings on outside the fade as before.
