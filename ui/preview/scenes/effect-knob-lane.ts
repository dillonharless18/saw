import { KEYS, song, sceneOf, EFFECTS_FOUND, SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, KEYS_THROUGH_SAWS_FILTER, KEYS_FILTER_SWEPT } from "../sceneParts";

export const shows = "The song with Keys showing through SAW's Filter: three lanes under the note editor, each headed by its knob's name with the effect after it and its top and bottom values beside it: Cutoff (a curve rising over four bars), Wobble Rate (drawn as steps, on a labelled line for each rate) and Wobble Depth (no curve: a dashed line where the knob is now, and a hint). The Filter's window is open with Cutoff and Wobble Rate greyed and \"follows its curve\" under each.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: KEYS_THROUGH_SAWS_FILTER, effectKnobs: KEYS_FILTER_SWEPT }), {
    plugins: { ...EFFECTS_FOUND, effects: [SAWS_REVERB_FOUND, SAWS_FILTER_FOUND, ...EFFECTS_FOUND.effects] },
    opening: { type: "knobLanes", lanes: ["Filter (SAW) \u203a Cutoff", "Filter (SAW) \u203a Wobble Rate", "Filter (SAW) \u203a Wobble Depth"], strip: "Keys", effect: "Filter" },
  });
