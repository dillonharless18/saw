# 74. SAW has no reverb of its own

Partly superseded by ADR 77: SAW's Reverb is back, as an effect in any slot, not as the shared reverb.

## Context

Mixer ticket 30. The user, 2026-12-15: "you should drop saw's reverb and
auto reverb send." Since buses and sends (mixer 29),
reverb comes from a reverb plugin on a bus that tracks send to. The shared reverb of ADR 28, its Size and Mix, the reverb
send on every strip and its curve, and the Reverb stem were a second way
to the same sound.

## Decision

- **Everything of the shared reverb goes.** The engine's Freeverb, its send
  bus and every strip's mono send; the project's size, mix and reverb sends;
  the reverb send curve; the Reverb row, slider, knob and lane; the Reverb
  stem; and every tool field and operation that named them. Supersedes
  ADR 28.
- **File version 16 reads an older file and drops what it had.** The project
  file never refused a field it does not know, so the old fields are read
  and dropped by the same reading. What sent to the old reverb is read by a
  second, lenient reading of the same text (`ReverbLeftBehind::in_file_text`),
  apart from the project, so the project itself holds nothing of it.
- **The open says once what sent to it.** When an opened project's tracks
  or buses sent to the old reverb (a send above 0, or a send curve), the
  open's notice names each and its amount, and says that a reverb plugin on
  a bus with sends gives it back. It joins any notice of missing audio.
  "Once" is the open that drops it: saving writes version 16 without the old
  fields, so a later open has nothing to say.
- **A tool call naming the reverb is refused, pointing to sends.** A call to
  set_project, change_track or set_view that gives reverb_size, reverb_mix,
  send_knobs, set_send, or a curve of the setting "send" is refused with
  that reason, nothing changed, even with a field's "leave it" value, so a
  caller working from an older description learns why rather than having
  the field ignored (`tool_input::the_old_reverb`).

## Consequences

- An old project plays drier than it did until a reverb plugin is put on a
  bus and its tracks send there.
- `EffectKind::Reverb`, the kind a plugin declares, stays: it names plugins,
  not SAW's own reverb.
- The ADRs before this one that speak of the reverb are kept as written.
