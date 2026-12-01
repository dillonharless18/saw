# SAW

SAW is a chat-first composing tool: you write music in a piano roll, and Claude reads and changes it with you. This glossary holds the words the app, its docs and its code use for the music and for how it gets in.

## Language

### Voice input

**Hum**:
A melody sung or hummed into the mic, one note at a time, during a take. Only the notes found in it are kept, not the sound.
_Avoid_: Vocal, voice recording, singing take

**Sung note**:
One note heard in a hum, with a pitch that need not be a whole semitone and a loudness. It is not yet a note in the project.
_Avoid_: Detected note, pitch event, hummed note
