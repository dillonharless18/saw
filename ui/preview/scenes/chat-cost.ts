import { spends, callOn } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, MELODY_ASKED, MELODY_SAID, writeMelody, MELODY, sceneOf } from "../sceneParts";

const FIRST_CALL = callOn({ input: 14, cacheWritten1h: 45_600, output: 2_350 });
const SECOND_CALL = callOn({ input: 220, cacheWritten1h: 2_600, cacheRead: 45_600, output: 410 });

export const shows = "The proposal scene with each scripted call carrying its token counts: the line under the chat says what the chat cost; click it for the breakdown.";

export const scene = (name: string) =>
  sceneOf(name, newProject, {
    scripts: [spends([FIRST_CALL], "", writeMelody), spends([SECOND_CALL], MELODY_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
    opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
  });
