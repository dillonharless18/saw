import { NO_PLUGINS, KEYS, song, sceneOf, LOWPASS, DELAY, ON_KEYS, BAR, SONG_TRACKS, NOT_INSTALLED, LOWPASS_LABEL } from "../sceneParts";
import type { EffectControl, EffectKnobsView, TrackView } from "../../bridge";
import { effectKnobsOf, knobNotOffered } from "../../testing/fakeBridge";

const KEYS_THROUGH_PLUGINS: TrackView[] = SONG_TRACKS.map((shown) => (shown.id === KEYS ? { ...shown, effects: [LOWPASS.id, NOT_INSTALLED], effectsOn: [true, true] } : shown));
const KEYS_LOWPASS_SLOT = 910;
const KEYS_MISSING_SLOT = 911;
const A_KNOB_THE_LOWPASS_TOOK_AWAY = 7;
const A_KNOB_OF_THE_MISSING_PLUGIN = 2;
const LOWPASS_CONTROLS: EffectControl[] = [
  { id: 0, name: "Cutoff", unit: "Hz", least: 10, most: 21800, value: 6900, rest: 6900, valueNames: [], row: 0 },
  { id: 1, name: "Resonance", unit: "dB", least: -20, most: 40, value: 0, rest: 0, valueNames: [], row: 0 },
];
const LOWPASS_READ = effectKnobsOf(ON_KEYS, 0, KEYS_LOWPASS_SLOT, LOWPASS_LABEL, LOWPASS_CONTROLS, {
  0: [
    { tick: 0, value: 0.3, bend: 0.4 },
    { tick: 4 * BAR, value: 0.95 },
  ],
});
const KEYS_PLUGIN_KNOBS: EffectKnobsView[] = [
  {
    ...LOWPASS_READ,
    knobs: [
      ...LOWPASS_READ.knobs,
      knobNotOffered(A_KNOB_THE_LOWPASS_TOOK_AWAY, [
        { tick: 0, value: 0.6 },
        { tick: 4 * BAR, value: 0.2 },
      ]),
    ],
  },
  {
    of: ON_KEYS,
    place: 1,
    slot: KEYS_MISSING_SLOT,
    effect: NOT_INSTALLED,
    state: "missing",
    knobs: [
      knobNotOffered(A_KNOB_OF_THE_MISSING_PLUGIN, [
        { tick: 0, value: 0.1 },
        { tick: 2 * BAR, value: 0.8 },
        { tick: 4 * BAR, value: 0.4 },
      ]),
    ],
  },
];
const LOWPASS_CUTOFF_LANE = `${LOWPASS_LABEL} \u203a Cutoff`;
const LOWPASS_KNOB_GONE_LANE = `${LOWPASS_LABEL} \u203a Knob ${A_KNOB_THE_LOWPASS_TOOK_AWAY}`;
const MISSING_PLUGINS_LANE = `${NOT_INSTALLED} \u203a Knob ${A_KNOB_OF_THE_MISSING_PLUGIN}`;

export const shows = "The song with Keys showing through a plugin the scan found (AULowpass) and one that is missing, three lanes shown under the note editor: AULowpass's Cutoff (a curve rising over four bars, read in Hz), a knob AULowpass no longer offers (greyed, \"Knob 7\", saying its curve is kept and not played), and the missing plugin's knob (greyed, saying the plugin is missing and its curves are kept). The greyed lanes take no clicks and have no Clear.";

export const scene = (name: string) =>
  sceneOf(name, song(KEYS, { tracks: KEYS_THROUGH_PLUGINS, effectKnobs: KEYS_PLUGIN_KNOBS }), {
    plugins: { ...NO_PLUGINS, effects: [LOWPASS, DELAY], notRunning: [{ of: ON_KEYS, effect: 1, state: "missing" }] },
    opening: { type: "lanes", lanes: [LOWPASS_CUTOFF_LANE, LOWPASS_KNOB_GONE_LANE, MISSING_PLUGINS_LANE] },
  });
