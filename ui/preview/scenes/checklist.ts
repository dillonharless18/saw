import { asks, stalls } from "../../testing/scriptedProvider";
import { KEYS, song, sceneOf } from "../sceneParts";
import type { ToolCall } from "../../model/provider";

const VERSE_ASKED = "Build the verse: drums, bass and chords.";
const VERSE_SO_FAR = "Drums are in. Writing the bass now…";
const verseChecklist = (id: string, drums: string, bass: string): ToolCall => ({
  id,
  name: "update_checklist",
  input: {
    title: "Building the verse",
    steps: [
      { step: "Drums", state: drums },
      { step: "Bass", state: bass },
      { step: "Chords", state: "not_started" },
    ],
  },
});

export const shows = "The song part-way through Claude building a verse: its plan as a checklist, Drums done, Bass working on now, Chords not started, with Stop showing.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks(verseChecklist("preview-plan", "working", "not_started")), asks(verseChecklist("preview-plan-2", "done", "working")), stalls(VERSE_SO_FAR)],
    opening: { type: "ask", question: VERSE_ASKED, shows: VERSE_SO_FAR },
  });
