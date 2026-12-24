import { asks, stalls } from "../../testing/scriptedProvider";
import { KEYS, song, VERSE_ASKED, VERSE_SO_FAR, verseChecklist, sceneOf } from "../sceneParts";

export const shows = "The song part-way through Claude building a verse: its plan as a checklist, Drums done, Bass working on now, Chords not started, with Stop showing.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS), {
    scripts: [asks(verseChecklist("preview-plan", "working", "not_started")), asks(verseChecklist("preview-plan-2", "done", "working")), stalls(VERSE_SO_FAR)],
    opening: { type: "ask", question: VERSE_ASKED, shows: VERSE_SO_FAR },
  });
