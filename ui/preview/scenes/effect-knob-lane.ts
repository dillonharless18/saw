import { KEYS, song, sceneOf, EFFECTS_FOUND, SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, KEYS_THROUGH_SAWS_FILTER, BAR } from "../sceneParts";
import { effectKnobsOf, sawsFilterControls } from "../../testing/fakeBridge";

const KEYS_FILTER_SLOT = 900;
const KEYS_FILTER_SWEPT = [
  effectKnobsOf({ strip: "track", track: KEYS }, 0, KEYS_FILTER_SLOT, "Filter (SAW)", sawsFilterControls(0, 20000, 0, [0, 50, 0]), {
    1: [
      { tick: 0, value: 0.25, bend: 0.4 },
      { tick: 4 * BAR, value: 1 },
    ],
    3: [
      { tick: 0, value: 0 },
      { tick: 4 * BAR, value: 3 / 9 },
      { tick: 6 * BAR, value: 4 / 9 },
      { tick: 7 * BAR, value: 5 / 9 },
    ],
  }),
];

export const shows = "The song with Keys showing through SAW's Filter: three lanes under the note editor, each headed by its knob's name with the effect after it and its top and bottom values beside it: Cutoff (a curve rising over four bars), Wobble Rate (drawn as steps, on a labelled line for each rate) and Wobble Depth (no curve: a dashed line where the knob is now, and a hint). The Filter's window is open with Cutoff and Wobble Rate greyed and \"follows its curve\" under each.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: KEYS_THROUGH_SAWS_FILTER, effectKnobs: KEYS_FILTER_SWEPT }), {
    plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, ...EFFECTS_FOUND.effects] },
    opening: { type: "knobLanes", lanes: ["Filter (SAW) \u203a Cutoff", "Filter (SAW) \u203a Wobble Rate", "Filter (SAW) \u203a Wobble Depth"], strip: "Keys", effect: "Filter" },
  });
