import { asks, says } from "../../testing/scriptedProvider";
import { newProject, SETTINGS_ASKED, SETTINGS_SAID, setProject, renameSynth, sceneOf } from "../sceneParts";

export const shows = "A new project after asking Claude for three changes in one turn: one \"Project changed\" card listing them.";

export const scene = (name: string) =>
  sceneOf(name, newProject, {
    scripts: [asks(setProject("preview-length", { length_bars: 8 }), setProject("preview-tempo", { tempo_bpm: 96 }), renameSynth), says(SETTINGS_SAID)],
    opening: { type: "ask", question: SETTINGS_ASKED, shows: SETTINGS_SAID },
  });
