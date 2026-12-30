import type { ProposedNote, SavedChatEntry, SetAsideView } from "../../bridge";
import { clipOverBars, track } from "../../testing/fakeBridge";
import { asks, says } from "../../testing/scriptedProvider";
import { BAR, BEAT, NEW_PROJECT_BARS, newProject, played, sceneOf, writeMelody, type Played } from "../sceneParts";

const SYNTH = 1;
const VERSE = 1;
const ENDING = 2;
const ASKED = "Fill the gap before the ending, and thin the verse a little.";
const SAID = "I wrote a short run into the gap and took out two notes of the verse. Press Original to see the ones that would go.";

const C5 = 72;
const A_SHARP_4 = 70;
const A4 = 69;
const G4 = 67;
const F_SHARP_4 = 66;
const E4 = 64;
const D_SHARP_4 = 63;
const C4 = 60;

const KEPT: Played[] = [
  [C4, 0, 2, 100],
  [E4, 2, 1, 127],
  [G4, 4, 2, 90],
  [C5, 6, 1, 127],
];
const GOING: Played[] = [
  [A_SHARP_4, 3, 1, 100],
  [D_SHARP_4, 5, 1, 100],
];
const ENDING_NOTES: Played[] = [
  [C5, 12, 1, 100],
  [G4, 13, 1, 90],
  [C4, 14, 2, 127],
];
const INTO_THE_GAP: ProposedNote[] = [
  [F_SHARP_4, 8],
  [A4, 9],
  [A_SHARP_4, 10],
  [D_SHARP_4, 11],
].map(([pitch, beat]) => ({ pitch, startTick: beat * BEAT, durationTicks: BEAT, velocity: 110, lyric: "" }));

const goingNotes = played(SYNTH, VERSE, GOING, 10);
const SET_ASIDE = 3;
const EARLIER_CARDS: SavedChatEntry[] = [
  { from: "user", text: "Give me a verse line." },
  { from: "claude", text: "A verse line that climbs to the octave.", proposal: { outcome: "accepted", variation: "", added: 7, undone: false, tracks: [] } },
  { from: "user", text: "Double it an octave up." },
  { from: "claude", text: "Doubled an octave up.", proposal: { outcome: "setaside", id: SET_ASIDE } },
];
const OCTAVE_UP: SetAsideView = {
  id: SET_ASIDE,
  why: "rejected",
  pickedForAll: 0,
  variations: [{ label: "" }],
  tracks: [{ name: "Synth", notes: 7, kinds: [{ kind: "new", notes: 7 }], summary: "The verse line an octave up.", trackId: SYNTH, picked: 0, leftOut: false }],
  cantBringBack: null,
};

export const shows =
  "Colours over a gap between clips, for bugs 445 and 505: a synth's verse (bars 1 and 2) and ending (bar 4) with a gap in bar 3, the cycle over bars 2 and 3, Claude's proposal writing a run into the gap and taking two verse notes out (press Original for their rings), and above it an accepted card and a set-aside one. Click a note to choose it. Set the browser's colour scheme to see the dark side or the light side.";

export const scene = (name: string) =>
  sceneOf(
    name,
    {
      ...newProject,
      setAside: [OCTAVE_UP],
      cycleOn: true,
      cycleRange: { startTick: BAR, endTick: 3 * BAR },
      tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(ENDING, "Ending", 4, 1, BAR)] })],
      notes: [...played(SYNTH, VERSE, KEPT, 1), ...goingNotes, ...played(SYNTH, ENDING, ENDING_NOTES, 40)],
    },
    {
      scripts: [asks(writeMelody), says(SAID)],
      proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: goingNotes.map(({ clipId, noteId }) => ({ clipId, noteId })), added: INTO_THE_GAP },
      opening: { type: "ask", question: ASKED, shows: SAID },
      earlier: EARLIER_CARDS,
    },
  );
