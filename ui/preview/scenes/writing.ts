import { asks, stalls } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, MELODY_ASKED, writeMelody, MELODY, sceneOf } from "../sceneParts";

const STILL_WRITING_SAID = "Writing the melody now, then a second take";

export const shows = "A new project with Claude's melody proposed and its reply still running: the card says \"Writing…\" with a moving edge, and Accept waits.";

export const scene = (name: string) =>
  sceneOf(name, newProject, {
    scripts: [asks(writeMelody), stalls(STILL_WRITING_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
    opening: { type: "ask", question: MELODY_ASKED, shows: STILL_WRITING_SAID },
  });
