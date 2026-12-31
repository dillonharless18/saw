# 202. Keep AI Out is refused whole, on a copy, in the core

## Context

locks-and-partial-accept ticket 01. The user wants to switch a track so that Claude, and every outside app (ADRs 37, 38), can read it but never change it, while their own edits work as always. AI changes a track in two ways: applied at once (`change_track`, `change_clip`, `mix_track`, plugin controls, `set_project`) or proposed (`write_notes`, `copy_bars`, `transform_notes`, put words on notes, a join, bring back, picking a variation). Ticket 02 will lock bars as well, so the refusal must be shaped so bars can join it.

## Decision

- **The switch is `Track::locked`**, changed only by `Command::SetTrackLocked`, an edit the user makes (one Undo step). No tool, of Claude or of an outside app, can send it: `change_track` has no field for it.
- **The check lives in the two funnels every AI change already passes through**, never in a tool: `Session::refused_on_a_copy` (the commands of an applied-at-once change, tried on a copy) and `Session::tried` (every variation proposed, joined or brought back). Both ask `locks.rs`: `kept_out_changed(before, after)` compares each kept-out track as stored (the `Track` and the clips it places) on the copy against the project; `kept_out_proposed` names the kept-out tracks a variation has a part on, unless the open proposal already holds that same part.
- **One rule for a change on several tracks: it is refused whole.** Nothing is done, and the reason (`CommandError::KeptOut`, `KeptOut`'s words) names the kept-out tracks and asks AI to make the change again without them. Leaving the kept-out tracks out silently would do something the user and Claude did not ask for, and Claude would report a change that did not happen in full.
- **A song-wide change is not a track change.** Tempo, key, length, metre and sections change no stored track, so they are allowed with a track kept out. Shortening the song keeps every clip as stored, so it is allowed too; `set_project` still goes through the copy, so a song-wide change that ever touches a stored track is refused.
- **A proposal open when a track is switched on stays open**, to hear. The track's part is **kept out**: read from the song wherever the proposal is read, never stored in it (ADR 207), and left out as a part the user leaves out (ADR 196) is, so audible, accept, set aside and bring back need no new path. A kept-out track cannot be taken in, by the card or by Claude (`PickError::KeptOut`); Accept takes the rest, and the kept-out part is set aside as a left-out one is. With nothing left to take, Accept is refused with the `KeptOut` reason. Switching it off takes the track back in only if it was kept out, never one the user left out.
- **Bring back of a part on a kept-out track is refused** (`BringBackError::KeptOut`), by the user's Bring back too: bringing it back would put AI's notes on the track.
- **Claude is told** in the context of each message which tracks keep AI out and that only the user's switch lets it back in (`Project::kept_out_in_words`), and outside apps in `project_overview`; nothing is added to the fixed text sent with every request.
- **Saved with the song as `keep_ai_out`.** The file says version 21 only when some track keeps AI out, else 20 as before, so older SAW refuses a file that has the switch (as a newer file) rather than drop it, and opens every other file as before.
- **Two tests list every tool**: the core's (`tests/all/keep_ai_out.rs`) checks every `OutsideAgent` method and every Claude entry point is refused on a kept-out track or changes no track; the MCP server's lists its tools; the page's (`ui/model/keepAiOut.test.ts`) lists every tool Claude is offered and every bridge call a tool can make. A new tool or bridge call fails one of them until it is sorted.

Considered and not taken:
- **A check in each tool.** A new tool would be unguarded until someone remembered.
- **Leaving the kept-out tracks out of a several-track change and doing the rest.** See above.
- **Version 21 for every file.** Older SAW would refuse every song saved by this one, for nothing.

## Consequences

- Ticket 02 (kept-out bars) adds bars to `KeptOut` and to the two checks in `locks.rs`; the funnels and the reason stay.
- A new way for AI to change a track must go through one of the two funnels, or the listing tests fail.
