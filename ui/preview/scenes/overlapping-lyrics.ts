import type { NoteView, ProposedNote } from "../../bridge";
import { asks, says } from "../../testing/scriptedProvider";
import { BAR, BEAT, C5, C_SHARP_5, NEW_PROJECT_BARS, newProject, played, sceneOf, writeMelody, type Played } from "../sceneParts";

const SYNTH = 1;
const RESUNG_ASKED = "Change the words of bars 3 and 4.";
const RESUNG_SAID = "I changed the words of bars 3 and 4 and left one note as it was. Press Original to see the words that were there.";

const sung = (notes: [Played, string][], firstNoteId: number): NoteView[] =>
  played(SYNTH, SYNTH, notes.map(([note]) => note), firstNoteId).map((note, place) => ({ ...note, lyric: notes[place][1] }));

const OVERLAPPING: NoteView[] = sung(
  [
    [[C5, 0, 2, 127], ""],
    [[C5, 1, 2, 10], "Hold"],
    [[C5, 4, 2, 24], ""],
    [[C5, 5, 2, 64], "on"],
    [[C_SHARP_5, 0, 2, 127], ""],
    [[C_SHARP_5, 1, 2, 10], "to"],
    [[C_SHARP_5, 4, 2, 64], ""],
    [[C_SHARP_5, 5, 2, 1], "me"],
  ],
  1,
);
const KEPT_UNDER_A_NEW_WORD: NoteView[] = sung([[[C5, 8, 2, 127], "far"]], 20);
const RESUNG: NoteView[] = sung(
  [
    [[C_SHARP_5, 8, 2, 100], "home"],
    [[C5, 12, 2, 127], "cold"],
    [[C_SHARP_5, 12, 2, 48], "night"],
  ],
  30,
);
const NEW_WORDS: ProposedNote[] = [
  { pitch: C5, startTick: 8 * BEAT, durationTicks: 2 * BEAT, velocity: 40, lyric: "near" },
  { pitch: C_SHARP_5, startTick: 8 * BEAT, durationTicks: 2 * BEAT, velocity: 20, lyric: "here" },
  { pitch: C5, startTick: 12 * BEAT, durationTicks: 2 * BEAT, velocity: 1, lyric: "warm" },
  { pitch: C_SHARP_5, startTick: 12 * BEAT, durationTicks: 2 * BEAT, velocity: 90, lyric: "day" },
];

export const shows =
  "Sung notes lying over other notes: in bars 1 and 2, quiet words over louder notes on C5 and C#5 that start a beat before them; in bars 3 and 4, Claude proposes new words, one over a note it keeps and three over notes it would replace. Press Original in the proposal bar to see the new words' outlines over the notes still drawn.";

export const scene = (name: string) =>
  sceneOf(
    name,
    { ...newProject, notes: [...OVERLAPPING, ...KEPT_UNDER_A_NEW_WORD, ...RESUNG] },
    {
      scripts: [asks(writeMelody), says(RESUNG_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: RESUNG.map(({ clipId, noteId }) => ({ clipId, noteId })), added: NEW_WORDS },
      opening: { type: "ask", question: RESUNG_ASKED, shows: RESUNG_SAID },
    },
  );
