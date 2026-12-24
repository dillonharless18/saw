import { asks, says } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, SUNG_LINE_ASKED, SUNG_LINE_SAID, SUNG_LINE, writeSungLine, sceneOf } from "../sceneParts";

export const shows = "A new project after asking Claude for a sung line: fourteen proposed notes with words on two rows, a white key and a black key, each going from velocity 1 to 127, the cycle on over bars 3 and 4. Press Original in the proposal bar to see them while the original is heard.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, cycleOn: true, cycleRange: { startTick: 2 * BAR, endTick: NEW_PROJECT_BARS * BAR } }, {
    scripts: [asks(writeSungLine), says(SUNG_LINE_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: SUNG_LINE },
    opening: { type: "ask", question: SUNG_LINE_ASKED, shows: SUNG_LINE_SAID },
  });
