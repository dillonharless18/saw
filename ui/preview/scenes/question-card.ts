import { asks, says } from "../../testing/scriptedProvider";
import { KEYS, song, sceneOf } from "../sceneParts";
import type { ToolCall } from "../../model/provider";

const CHORUS_ASKED = "Give the chorus more lift.";
const CHORUS_QUESTIONS: ToolCall = {
  id: "preview-questions",
  name: "ask_user",
  input: {
    questions: [
      {
        question: "How should the chorus lift?",
        choices: [
          { label: "Push the tempo to 104", line: "A clear rise in drive; the verse stays at 96." },
          { label: "Add a pad an octave up", line: "Same tempo, wider and brighter." },
          { label: "Drop the drums for bar 5", line: "A breath before the chorus lands." },
        ],
        recommended: 1,
      },
      {
        question: "Keep the bass line as it is?",
        choices: [
          { label: "Keep it", line: "" },
          { label: "Let it follow the new part", line: "Rewritten to sit under the chorus." },
        ],
        recommended: -1,
      },
    ],
  },
};

export const shows = "The song after asking Claude for more lift in the chorus: a card asking two questions, the first showing with three choices, the recommended one first, and an Other box. Answer to see the next.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks(CHORUS_QUESTIONS), says("Done.")],
    opening: { type: "ask", question: CHORUS_ASKED, shows: "How should the chorus lift?" },
  });
