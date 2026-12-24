import { asks, says } from "../../testing/scriptedProvider";
import { newProject, setProject, sceneOf } from "../sceneParts";
import type { ToolCall } from "../../model/provider";

const SETTINGS_ASKED = "Make it eight bars, a bit slower, and call the synth Lead.";
const SETTINGS_SAID = "Eight bars at 96 bpm, and the synth is Lead now.";
const renameSynth: ToolCall = {
  id: "preview-rename",
  name: "change_track",
  input: { operation: "rename", track: "Synth", name: "Lead", sound: "none" },
};

export const shows = "A new project after asking Claude for three changes in one turn: one \"Project changed\" card listing them.";

export const scene = (name: string) =>
  sceneOf(name, newProject, {
    scripts: [asks(setProject("preview-length", { length_bars: 8 }), setProject("preview-tempo", { tempo_bpm: 96 }), renameSynth), says(SETTINGS_SAID)],
    opening: { type: "ask", question: SETTINGS_ASKED, shows: SETTINGS_SAID },
  });
