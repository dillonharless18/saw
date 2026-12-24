import { asks, says } from "../../testing/scriptedProvider";
import { BASS, song, MIXED_TRACKS, sceneOf, MATRIX_REVERB, REVERB_FOUND, REVERB_ASKED, REVERB_SAID, settingUpReverb } from "../sceneParts";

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
