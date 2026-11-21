// How notes are written out for people: the same notation the Rust core
// gives Claude (see `notation.rs`), so what you read matches what it reads.

const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/** A MIDI pitch as a note name with sharps; middle C (60) is C4. */
export function pitchName(pitch: number): string {
  return `${NOTE_NAMES[pitch % 12]}${Math.floor(pitch / 12) - 1}`;
}
