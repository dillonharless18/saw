import { chordOf, type Chord } from "../model/voicing/chords";
import { pitchOf, type Pitch } from "../model/voicing/pitches";

export function pitchesOf(names: string): Pitch[] {
  return names
    .split(/\s+/)
    .filter((name) => name !== "")
    .map((name) => {
      const pitch = pitchOf(name);
      if (pitch === null) throw new Error(`${name} isn't a note name`);
      return pitch;
    });
}

export function chordFrom(symbol: string): Chord {
  const read = chordOf(symbol);
  if ("refused" in read) throw new Error(read.refused);
  return read.chord;
}
