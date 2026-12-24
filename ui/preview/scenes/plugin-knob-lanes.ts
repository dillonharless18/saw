import { NO_PLUGINS, KEYS, song, sceneOf, LOWPASS, DELAY, ON_KEYS, KEYS_THROUGH_PLUGINS, KEYS_PLUGIN_KNOBS, LOWPASS_CUTOFF_LANE, LOWPASS_KNOB_GONE_LANE, MISSING_PLUGINS_LANE } from "../sceneParts";

export const shows = "The song with Keys showing through a plugin the scan found (AULowpass) and one that is missing, three lanes shown under the note editor: AULowpass's Cutoff (a curve rising over four bars, read in Hz), a knob AULowpass no longer offers (greyed, \"Knob 7\", saying its curve is kept and not played), and the missing plugin's knob (greyed, saying the plugin is missing and its curves are kept). The greyed lanes take no clicks and have no Clear.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: KEYS_THROUGH_PLUGINS, effectKnobs: KEYS_PLUGIN_KNOBS }), {
    plugins: { ...NO_PLUGINS, effects: [LOWPASS, DELAY], notRunning: [{ of: ON_KEYS, effect: 1, state: "missing" }] },
    opening: { type: "lanes", lanes: [LOWPASS_CUTOFF_LANE, LOWPASS_KNOB_GONE_LANE, MISSING_PLUGINS_LANE] },
  });
