import type { ProposedNote } from "../../bridge";
import { clipOverBars, track } from "../../testing/fakeBridge";
import { asks, says } from "../../testing/scriptedProvider";
import { BAR, BEAT, NEW_PROJECT_BARS, newProject, played, sceneOf, writeMelody, type Played } from "../sceneParts";

const SYNTH = 1;
const VERSE = 1;
const ENDING = 2;
const THINNED_ASKED = "Thin out the synth part.";
const THINNED_SAID = "I took out most of the notes and left a few to breathe. Press Original to see the ones that would go.";

const C5 = 72;
const B4 = 71;
const A_SHARP_4 = 70;
const G4 = 67;
const E4 = 64;
const D_SHARP_4 = 63;
const C4 = 60;

const KEPT: Played[] = [
  [C4, 0, 2, 80],
  [E4, 5, 1, 127],
];
const GOING: Played[] = [
  [C5, 0, 1, 80],
  [B4, 1, 1, 127],
  [A_SHARP_4, 2, 1, 80],
  [E4, 4, 1, 80],
  [G4, 6, 0.125, 127],
  [D_SHARP_4, 7, 1, 127],
];
const ENDING_NOTES: Played[] = [
  [C5, 12, 1, 100],
  [B4, 13, 1, 80],
  [A_SHARP_4, 14, 1.5, 127],
];

const keptNotes = played(SYNTH, VERSE, KEPT, 1);
const goingNotes = [...played(SYNTH, VERSE, GOING, 10), ...played(SYNTH, ENDING, ENDING_NOTES, 40)];
const LEFT_TO_BREATHE: ProposedNote[] = [{ pitch: G4, startTick: 14 * BEAT, durationTicks: 2 * BEAT, velocity: 100, lyric: "" }];

export const shows =
  "Claude proposes thinning out a synth part: most notes would go. Press Original in the proposal bar to see the notes that would go ringed: on white and black rows, beside the line between B and C, abutting a kept note, a very short note, under the cycle over bars 2 and 3, and in the second clip, starting at its edge just after the gap in bar 3.";

export const scene = (name: string) =>
  sceneOf(
    name,
    {
      ...newProject,
      cycleOn: true,
      cycleRange: { startTick: BAR, endTick: 3 * BAR },
      tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(ENDING, "Ending", 4, 1, BAR)] })],
      notes: [...keptNotes, ...goingNotes],
    },
    {
      scripts: [asks(writeMelody), says(THINNED_SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: goingNotes.map(({ clipId, noteId }) => ({ clipId, noteId })), added: LEFT_TO_BREATHE },
      opening: { type: "ask", question: THINNED_ASKED, shows: THINNED_SAID },
    },
  );
