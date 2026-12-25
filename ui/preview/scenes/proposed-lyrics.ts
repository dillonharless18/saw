import { asks, says } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, sceneOf, BEAT, sungQuietToLoud, A_NOTE_THE_STAND_IN_REPLACES } from "../sceneParts";
import type { ProposedNote } from "../../bridge";
import type { ToolCall } from "../../model/provider";

const SUNG_LINE_ASKED = "Write a sung line for bars 1 to 4.";
const SUNG_LINE_SAID = "I wrote a sung line over bars 1 to 4 on C5 and C#5, from a whisper to full voice. Press Original to hear what was there.";
const SUNG_LINE: ProposedNote[] = sungQuietToLoud(2 * BEAT);
const writeSungLine: ToolCall = {
  id: "preview-sung-line",
  name: "write_notes",
  input: {
    track: "Synth",
    start_bar: 1,
    end_bar: 4,
    notes: A_NOTE_THE_STAND_IN_REPLACES,
    variation: "",
    extend: false,
    summary: "A sung line over bars 1 to 4 on C5 and C#5, from a whisper to full voice.",
  },
};

export const shows = "A new project after asking Claude for a sung line: fourteen proposed notes with words on two rows, a white key and a black key, each going from velocity 1 to 127, the cycle on over bars 3 and 4. Press Original in the proposal bar to see them while the original is heard.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, cycleOn: true, cycleRange: { startTick: 2 * BAR, endTick: NEW_PROJECT_BARS * BAR } }, {
    scripts: [asks(writeSungLine), says(SUNG_LINE_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: SUNG_LINE },
    opening: { type: "ask", question: SUNG_LINE_ASKED, shows: SUNG_LINE_SAID },
  });
