import { asks, says } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, MELODY_ASKED, MELODY_SAID, writeMelody, MELODY, sceneOf } from "../sceneParts";

export const shows = "Claude's melody open over bars 1 to 4, with the cycle over bars 3 and 4: the card offers to accept only those bars.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, cycleRange: { startTick: 2 * BAR, endTick: 4 * BAR }, cycleOn: true }, {
    scripts: [asks(writeMelody), says(MELODY_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
    opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
  });
