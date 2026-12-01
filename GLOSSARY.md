# SAW

SAW is a chat-first composing tool: you write music in a piano roll, and Claude reads and changes it with you. This glossary holds the words the app, its docs and its code use for the music and for how it gets in.

## Language

### Voice input

**Hum**:
A melody sung or hummed into the mic, one note at a time, during a take, which becomes notes on the track being recorded. The sound itself is not kept.
_Avoid_: Vocal, voice recording, singing take

**Sung note**:
One note found in a hum: where it starts and how long it lasts in the hum, its pitch, which need not be a whole semitone, and how loud it was. It is not yet a note in the project.
_Avoid_: Detected note, pitch event, hummed note
