import { asks, says } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, MELODY_ASKED, MELODY_SAID, writeMelody, MELODY, sceneOf } from "../sceneParts";

export const shows = "A new project after asking Claude for a melody: Claude's reply and the open proposal.";

export const scene = (name: string) =>
  sceneOf(name, newProject, {
    scripts: [asks(writeMelody), says(MELODY_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
    opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
  });
