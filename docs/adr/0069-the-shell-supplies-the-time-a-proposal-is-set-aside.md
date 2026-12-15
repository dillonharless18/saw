# 69. The shell supplies the time a proposal is set aside

## Context

Rejecting, replacing or setting a proposal aside through a hand edit, undo,
redo, a track or clip change or a length that cuts it off all end in
`Session::set_open_aside`, which read `SystemTime::now()`. That time is saved
with the chat, so replaying the same actions could save different data, and
the rejection test could only bound the time between two clock reads
(architecture review, 2026-12-07, finding 3). About 25 internal routes and
well over a thousand call sites (`edit`, `undo`, `reject`, every proposing
tool) reach that function.

## Decision

- **The session holds the time of the action in hand.** `Session::act_at`
  sets it, and every set-aside record takes it. A new session starts at
  `UNIX_EPOCH`, so the session never reads the clock.
- **The shell stamps it as the action comes in.** The desktop takes its
  session only through `session_taken_now`, which stamps the wall clock, for
  reads too, so there is one way in and none that forgets. The MCP
  server stamps each changing request with the time it took when the request
  arrived (`Asked::at`), in `worked_on`, which every changing tool goes
  through.
- **No `now` argument on each transition.** It would touch every caller of
  every route above for no more repeatability: given the same action times,
  the session ends the same either way.

## Consequences

- Tests set fixed times with `act_at` and check the exact time kept.
- A shell that took the session another way, without stamping, would keep
  the previous action's time (or 1970 for a new session). New desktop code
  takes the session through `session_taken_now`; a new MCP route goes through
  `worked_on`.
