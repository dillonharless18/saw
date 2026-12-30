import { asks, says } from "../../testing/scriptedProvider";
import { BAR, NEW_PROJECT_BARS, newProject, MELODY_ASKED, MELODY_SAID, writeMelody, MELODY, sceneOf } from "../sceneParts";
import type { SavedChatEntry, SetAsideView } from "../../bridge";

const pluckRow = (notes: number, removed: number) => ({
  name: "Synth",
  notes: notes + removed,
  kinds: [
    { kind: "new", notes },
    { kind: "removed", notes: removed },
  ].filter((count) => count.notes > 0),
  summary: "A plucked line that climbs through the bar.",
});
const KEPT_ID = 3;
const EARLIER_CARDS: SavedChatEntry[] = [
  { from: "user", text: "Give me a background line, two ways." },
  { from: "claude", text: "Two takes: a busy one and a sparse background.", proposal: { outcome: "accepted", variation: "background", added: 40, undone: false, tracks: [pluckRow(40, 25)] } },
  { from: "user", text: "Try a bass under it." },
  { from: "claude", text: "Here is a walking bass.", proposal: { outcome: "discarded" } },
  { from: "user", text: "Double the line an octave up." },
  { from: "claude", text: "Doubled an octave up.", proposal: { outcome: "setaside", id: KEPT_ID } },
];
const KEPT_OCTAVE_UP: SetAsideView = {
  id: KEPT_ID,
  why: "rejected",
  pickedForAll: 0,
  variations: [{ label: "" }],
  tracks: [{ ...pluckRow(12, 0), trackId: 1, picked: 0, leftOut: false }],
  cantBringBack: null,
};

export const shows = "A saved song whose earlier chat holds an accepted card, a discarded one and one set aside, each folded to its headline, above an open card ready for you. Reject it and press its Bring back to see a card that reads Brought back below.";

export const scene = (name: string) =>
  sceneOf(name, { ...newProject, setAside: [KEPT_OCTAVE_UP] }, {
    scripts: [asks(writeMelody), says(MELODY_SAID)],
    proposal: { range: { startTick: 0, endTick: NEW_PROJECT_BARS * BAR }, removed: [], added: MELODY },
    opening: { type: "ask", question: MELODY_ASKED, shows: MELODY_SAID },
    earlier: EARLIER_CARDS,
  });
