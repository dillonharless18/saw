import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import type { Bridge } from "../bridge";
import { SOUNDS } from "../testing/fakeSounds";
import { claudeToolSpecs, type OfferedToolName } from "./tools";

type BridgeCall = keyof Bridge;

const REFUSED_IN_THE_CORE: readonly BridgeCall[] = [
  "writeNotes",
  "copyBars",
  "copyNotes",
  "transformNotes",
  "putWordsOnNotes",
  "changeTrack",
  "changeClip",
  "mixTrack",
  "setProject",
  "claudeBringsBack",
  "pickVariationNamed",
  "pluginControls",
];

const CHANGES_NO_TRACK: readonly BridgeCall[] = [
  "readRegion",
  "checkMix",
  "listSetAside",
  "restartPluginNamed",
  "claudeMayImport",
  "toolRequest",
  "setStressOverride",
  "setSyllableSplit",
  "setWordWay",
  "setPlaceStress",
  "setLens",
  "savedLenses",
  "keepSavedLenses",
  "startNewSavedLenses",
];

const ON_A_TRACK: { readonly [name in OfferedToolName]: BridgeCall | "nothing" } = {
  read_region: "nothing",
  plugin_controls: "pluginControls",
  write_notes: "writeNotes",
  copy_bars: "copyBars",
  transform_notes: "transformNotes",
  put_words_on_notes: "putWordsOnNotes",
  set_project: "setProject",
  change_track: "changeTrack",
  change_clip: "changeClip",
  mix_track: "mixTrack",
  set_view: "nothing",
  set_notes_behind: "nothing",
  pick_variation: "pickVariationNamed",
  propose_lyrics: "nothing",
  lyrics_list: "nothing",
  offer_lines: "nothing",
  ask_user: "nothing",
  update_checklist: "nothing",
  look_at_window: "nothing",
  export_track: "nothing",
  restart_plugin: "nothing",
  check_lyric_stress: "nothing",
  mark_word_stress: "nothing",
  check_voice_leading: "nothing",
  voice_chords: "writeNotes",
  suggest_substitutions: "nothing",
  rewrite_chords: "writeNotes",
  chart_in_numbers: "nothing",
  write_from_numbers: "writeNotes",
  write_pattern: "writeNotes",
  find_schemata: "nothing",
  insert_schema: "writeNotes",
  check_mix: "nothing",
  set_lens: "nothing",
  save_lens: "nothing",
  set_the_tone: "nothing",
  set_aside_proposals: "claudeBringsBack",
};

const source = (file: string) => readFileSync(join(__dirname, file), "utf8");

const bridgeCallsIn = (text: string): string[] =>
  [...text.matchAll(/Pick<Bridge, ([^>]*)>/g)].flatMap(([, names]) => [...(names ?? "").matchAll(/"(\w+)"/g)].map(([, name]) => name ?? ""));

describe("keep AI out reaches every tool Claude is offered", () => {
  it("names, for every tool, the bridge call that would change a track", () => {
    const offered = Object.keys(claudeToolSpecs({ scales: [], sounds: SOUNDS })).sort();

    expect(Object.keys(ON_A_TRACK).sort()).toEqual(offered);
  });

  it("sends every change to a track through a call the core refuses on a kept-out track", () => {
    const changing = Object.values(ON_A_TRACK).filter((call) => call !== "nothing");

    expect(changing.filter((call) => !REFUSED_IN_THE_CORE.includes(call as BridgeCall))).toEqual([]);
  });

  it("knows every bridge call a tool can make, so a new one is sorted before it ships", () => {
    const calls = new Set([...bridgeCallsIn(source("tools.ts")), ...bridgeCallsIn(source("lensTools.ts")), ...bridgeCallsIn(source("toolRequests.ts"))]);
    const known = new Set<string>([...REFUSED_IN_THE_CORE, ...CHANGES_NO_TRACK]);

    expect([...calls].filter((call) => !known.has(call))).toEqual([]);
  });
});
