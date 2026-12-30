import type { NoteView } from "../../bridge";
import { chordName, type Chord } from "../voicing/chords";
import { chordsHeard } from "../voicing/voiceChordsRun";

export interface PlacedChord {
  chord: Chord;
  startTick: number;
}

export interface TickSpan {
  fromTick: number;
  toTick: number;
}

const isNamed = (event: { chord: Chord | null; startTick: number }): event is PlacedChord => event.chord !== null;

const joinedRepeats = (chords: readonly PlacedChord[]): PlacedChord[] =>
  chords.filter((each, at) => at === 0 || chordName(each.chord) !== chordName(chords[at - 1].chord));

export const progressionOf = (notes: readonly NoteView[], span: TickSpan): PlacedChord[] =>
  joinedRepeats(chordsHeard(notes, span).map(({ chord, startTick }) => ({ chord, startTick })).filter(isNamed));
