import type { ProposedNote } from "../../bridge";
import type { ToolCall } from "../../model/provider";
import { asks, says } from "../../testing/scriptedProvider";
import { A_NOTE_THE_STAND_IN_REPLACES, BAR, BEAT, C5, NEW_PROJECT_BARS, newProject, notesOfTrackOne, sceneOf, sungQuietToLoud } from "../sceneParts";

const SUNG = notesOfTrackOne(sungQuietToLoud(BEAT));
const ASKED = "Write a melody for bars 3 and 4.";
const SAID = "I wrote a short line over bars 3 and 4.";
const writeBarsThreeAndFour: ToolCall = {
  id: "preview-bars-three-and-four",
  name: "write_notes",
  input: { track: "Synth", start_bar: 3, end_bar: 4, notes: A_NOTE_THE_STAND_IN_REPLACES, variation: "", extend: false, summary: SAID },
};
const PROPOSED: ProposedNote[] = [0, 1, 2, 3].map((place) => ({ pitch: C5, startTick: 2 * BAR + place * BEAT * 2, durationTicks: BEAT, velocity: 100, lyric: "" }));

export const shows = "A new project with fourteen sung notes in bars 1 and 2, velocity 1 to 127 on a white key and a black key, and a proposal over bars 3 and 4: the words in bars 1 and 2 are seen through the shade outside the proposal.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, trackId: 1, notes: SUNG }, {
    scripts: [asks(writeBarsThreeAndFour), says(SAID)],
    proposal: { range: { startTick: 2 * BAR, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: PROPOSED },
    opening: { type: "ask", question: ASKED, shows: SAID },
  });
