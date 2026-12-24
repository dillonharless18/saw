import { asks, says } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, MELODY_ASKED, MELODY_SAID, writeMelody, EARLIER_CARDS, KEPT_OCTAVE_UP, MELODY, sceneOf } from "../sceneParts";

export const shows = "A saved song whose earlier chat holds an accepted card, a discarded one and one set aside, each folded to its headline, above an open card ready for you. Reject it and press its Bring back to see a card that reads Brought back below.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, setAside: [KEPT_OCTAVE_UP] }, {
    scripts: [asks(writeMelody), says(MELODY_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
    opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
    earlier: EARLIER_CARDS,
  });
