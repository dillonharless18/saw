import { asks, says } from "../../testing/scriptedProvider";
import { BASS, song, MIXED_TRACKS, sceneOf, MATRIX_REVERB, NO_PLUGINS, LOWPASS, DELAY } from "../sceneParts";
import type { PluginsView } from "../../bridge";
import type { ToolCall } from "../../model/provider";

const REVERB_FOUND: PluginsView = { ...NO_PLUGINS, effects: [LOWPASS, DELAY, MATRIX_REVERB] };
const REVERB_ASKED = "Put some reverb on the keys.";
const REVERB_SAID = "Keys sends 25% to a new Reverb bus, through your AUMatrixReverb.";
const settingUpReverb = (id: string, input: object): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add_bus", track: "", name: "", sound: "none", amount: 0, setting: "none", points: [], plugin: "", sound_settings: "", controls: "", ...input },
});

export const shows = "The mixed song in Mix after asking Claude to put some reverb on the keys: Claude's card lists a new Reverb bus, AUMatrixReverb (a reverb the scan found) on it, and Keys sending 25% to it, and Mix shows the Reverb strip and Keys' send.";

export const scene = (name: string) =>
  sceneOf(name, song(BASS, { tracks: MIXED_TRACKS, masterVolume: 85, arrangement: "mix" }), {
    plugins: REVERB_FOUND,
    scripts: [
      asks(
        settingUpReverb("preview-reverb-bus", { operation: "add_bus", name: "Reverb" }),
        settingUpReverb("preview-reverb-effect", { operation: "add_effect", track: "Reverb", plugin: MATRIX_REVERB.id }),
        settingUpReverb("preview-reverb-send", { operation: "set_send", track: "Keys", name: "Reverb", amount: 25 }),
      ),
      says(REVERB_SAID),
    ],
    opening: { type: "ask", question: REVERB_ASKED, shows: REVERB_SAID },
  });
