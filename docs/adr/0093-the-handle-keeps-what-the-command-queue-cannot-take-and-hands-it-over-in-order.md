# 93. The handle keeps what the command queue cannot take and hands it over in order

## Context

The engine's handle talks to the audio thread through one ring of 256
commands (`COMMAND_QUEUE_CAPACITY`). A command that found it full was
dropped, and only play and stop looked at the answer (bug 403). Since
ADR 91 one edit can need far more: a latent plugin on a bus reached by
300 tracks sends 300 stand-in chains, a room for every chained track
and one for the buses; opening a project hands every plugin chain over
and then loads. What was dropped was lost: a strip's plugins, a track
worked ahead, or the room a hold-back needs, so tracks were heard late
without a word, live and in exports. The user, 2026-12-23: "make sure
that no matter how many buses you send to, it plays on time."

## Decision

- **Every command joins a waiting line on the handle** and the handle
  hands over, in order, as many as the ring has room for. Nothing jumps
  the line, so a play sent after a load still arrives after it.
- **`hand_over_what_waits` frees what the audio thread handed back and
  then hands over what fits.** Every send calls it; the app's reporter
  calls it every 33 ms; offline renders call it between taking commands
  in until nothing waits.
- **Rooms to line up are made when handed over.** A track's chain
  waits without its room and is given one of the size of the moment as
  it enters the ring. When the most latency reached grows, the room asks
  still waiting are taken out and one ask for each chained track and one
  for the buses go to the front of the line, ahead of any bus chain that
  needs them; each becomes a room of the size of the moment as it enters
  the ring. A room only grows and fits whatever chain is on the track
  when it arrives, so the later ask always supersedes the earlier, and a
  chain still waiting gets its room with it. 64 latent buses put on in a
  chain over 1000 tracks keep about 2000 things waiting, not 64 000
  rooms.
- **`Sent::Stalled` means only that the audio thread has not run for a
  second.** Nothing is refused any more.
- **The audio thread is unchanged.** It pops what the ring holds; no
  allocation or lock is added there. Each visit of the handle frees what
  was handed back, then hands over at most as many commands as the ring
  had free places, so a visit adds no more than a ring's worth to what
  the audio thread can hand back before the next free.

Rejected: a ring grown by handing the audio thread a bigger one (one
callback could then take thousands of commands, and every hand-back
ring would have to grow with it); fewer commands carrying whole state
(no bound: opening 1000 tracks with plugins is still 1000 chains); a
larger ring (some project always passes it).

## Consequences

- Nothing the handle is told is dropped, at any project size SAW
  allows, live, on opening and in exports.
- A burst past 256 commands arrives over several audio callbacks and
  reporter visits: about 8 visits, a quarter of a second, for 2000.
  Until it is all in, the engine plays the edit part applied, in order:
  some tracks may not yet be worked ahead, so they are heard late for
  those callbacks. A press of play or stop waits its turn behind it.
- The hand-back rings can still fill when what was handed over goes
  quiet all at once; what does not fit is leaked, not freed (bug 406).
- The waiting line is unbounded and lives off the audio thread; if the
  audio thread stops, it grows until the handle is dropped.
- ADR 91's last consequence and ADR 92's note on a full queue are
  amended by this ADR.
