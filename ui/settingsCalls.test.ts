import { describe, expect, it } from "vitest";

import { appSettingsCallsFor, settingsCallsFor, type AppSettingsBridge, type SettingsBridge } from "./settingsCalls";
import { project } from "./testing/rollFixture";
import type { ViewPlan } from "./viewChange";

const NOTHING_ASKED: ViewPlan = {
  colours: null,
  showTrack: null,
  gridTicks: null,
  range: null,
  selection: null,
  selectionToTell: null,
  othersShown: null,
  recordInput: null,
  keySnap: null,
  metronome: null,
  countIn: null,
  recordSnap: null,
  clipsShown: null,
  soundMenus: null,
  click: null,
  trackHeads: null,
  theme: null,
  toolbarHidden: null,
  strip: null,
  paneWidths: null,
  songMapHeight: null,
  layout: null,
  settings: [],
  done: [],
};

function bridgeTellingWhatIsSet() {
  const set: string[] = [];
  let now = project;
  const told = (what: string, after = project) => {
    set.push(what);
    now = after;
    return Promise.resolve(now);
  };
  const bridge: SettingsBridge = {
    applyLayout: (name) => told(`layout ${name}`, { ...project, trackHeads: { pan: false, notesBehind: true } }),
    saveLayoutAs: async (name) => void set.push(`save layout ${name}`),
    updateLayout: async (name) => void set.push(`update layout ${name}`),
    deleteLayout: async (name) => void set.push(`delete layout ${name}`),
    setOthersShown: (shown) => told(`othersShown ${shown}`),
    setRecordInput: (input) => told(`recordInput ${input}`),
    setKeySnap: (on) => told(`keySnap ${on}`),
    setMetronome: (on) => told(`metronome ${on}`),
    setCountIn: (on) => told(`countIn ${on}`),
    setRecordSnap: (on) => told(`recordSnap ${on}`),
    setClipsShown: (shown) => told(`clipsShown ${shown}`),
    setSoundMenus: (shown) => told(`soundMenus ${shown}`),
    setGrid: (ticks) => told(`grid ${ticks}`),
    setToolbarHidden: (hidden) => told(`toolbarHidden ${hidden.join(",")}`, now),
    setTrackHeads: (heads) => told(`trackHeads ${JSON.stringify(heads)}`, now),
    setPaneWidths: (widths) => told(`paneWidths ${JSON.stringify(widths)}`, now),
    setSongMapHeight: (height) => told(`songMapHeight ${height}`, now),
    setTrackSetting: (trackId, setting) => told(`track ${trackId} ${JSON.stringify(setting)}`),
  };
  return { bridge, set };
}

async function setInTurn(plan: ViewPlan) {
  const { bridge, set } = bridgeTellingWhatIsSet();
  let shown = project;
  for (const call of settingsCallsFor(plan, bridge)) shown = await call(shown);
  return set;
}

describe("the settings a view plan asks for", () => {
  it("are none when the plan asks for none", async () => {
    expect(await setInTurn(NOTHING_ASKED)).toEqual([]);
  });

  it("are each one asked for, in the plan's order, the track settings last", async () => {
    const plan: ViewPlan = {
      ...NOTHING_ASKED,
      othersShown: false,
      recordInput: "voice",
      keySnap: true,
      metronome: false,
      countIn: false,
      recordSnap: true,
      clipsShown: true,
      gridTicks: 480,
      toolbarHidden: ["cycle", "tempo"],
      settings: [
        { trackId: 2, setting: { type: "muted", on: true } },
        { trackId: 1, setting: { type: "soloed", on: false } },
      ],
    };

    expect(await setInTurn(plan)).toEqual([
      "othersShown false",
      "recordInput voice",
      "keySnap true",
      "metronome false",
      "countIn false",
      "recordSnap true",
      "clipsShown true",
      "grid 480",
      "toolbarHidden cycle,tempo",
      'track 2 {"type":"muted","on":true}',
      'track 1 {"type":"soloed","on":false}',
    ]);
  });

  it("apply the layout first, so the parts asked beside it change the layout applied, keeping its other parts", async () => {
    const plan: ViewPlan = { ...NOTHING_ASKED, layout: { name: "Mix", action: "apply" }, toolbarHidden: ["tempo"], trackHeads: { pan: true, notesBehind: null } };

    expect(await setInTurn(plan)).toEqual(["layout Mix", "toolbarHidden tempo", 'trackHeads {"pan":true,"notesBehind":true}']);
  });

  it("change only the pane width asked for, keeping the other as the window has it", async () => {
    const plan: ViewPlan = { ...NOTHING_ASKED, paneWidths: { trackList: null, chat: 420 } };

    expect(await setInTurn(plan)).toEqual(['paneWidths {"trackList":280,"chat":420}']);
  });

  it("set the song map's height asked for, on its own", async () => {
    expect(await setInTurn({ ...NOTHING_ASKED, songMapHeight: 240 })).toEqual(["songMapHeight 240"]);
  });

  it("save, update or delete a layout last, so it keeps the rest of the change", async () => {
    for (const action of ["save", "update", "delete"] as const) {
      expect(await setInTurn({ ...NOTHING_ASKED, layout: { name: "Mix", action }, metronome: true })).toEqual(["metronome true", `${action} layout Mix`]);
    }
  });

  it("leave out every switch the plan leaves as it is, even beside one it turns off", async () => {
    expect(await setInTurn({ ...NOTHING_ASKED, countIn: false })).toEqual(["countIn false"]);
  });

  it("are only made when called, not when listed", () => {
    const { bridge, set } = bridgeTellingWhatIsSet();

    settingsCallsFor({ ...NOTHING_ASKED, metronome: true }, bridge);

    expect(set).toEqual([]);
  });
});

const EVERY_APP_SETTING_ASKED: ViewPlan = {
  ...NOTHING_ASKED,
  click: { volume: 50, semitones: null, lengthMs: null },
  theme: "dark",
  colours: { keep: "Sunset", name: "Sunset", theme: null, made: false, turned: [], before: "SAW" },
  strip: ["lens", "chat"],
};

function appBridgeTellingWhatIsSet() {
  const set: string[] = [];
  const bridge: AppSettingsBridge = {
    clickSound: async () => ({ volume: 80, semitones: 2, lengthMs: 40 }),
    setClickSound: async (sound) => void set.push(`click ${JSON.stringify(sound)}`),
    setTheme: async (theme) => void set.push(`theme ${theme}`),
    setColourTheme: async (name) => void set.push(`colours ${name}`),
    setStrip: async (strip) => void set.push(`strip ${strip.map(({ id, shown }) => (shown ? id : `-${id}`)).join(" ")}`),
  };
  return { bridge, set };
}

describe("the app-wide settings a view plan asks for", () => {
  it("are none when the plan asks for none", () => {
    expect(appSettingsCallsFor(NOTHING_ASKED, appBridgeTellingWhatIsSet().bridge)).toEqual([]);
  });

  it("are the click, the brightness, the colours and the strip, in that order, each with the words its failure starts with", () => {
    expect(appSettingsCallsFor(EVERY_APP_SETTING_ASKED, appBridgeTellingWhatIsSet().bridge).map((call) => call.notChanged)).toEqual([
      "the metronome's click was not changed",
      "the brightness was not changed",
      "the colours were not changed",
      "the strip was not changed",
    ]);
  });

  it("change only the parts asked for, keeping the rest as they are now", async () => {
    const { bridge, set } = appBridgeTellingWhatIsSet();
    for (const call of appSettingsCallsFor(EVERY_APP_SETTING_ASKED, bridge)) await call.set();

    expect(set).toEqual([
      'click {"volume":50,"semitones":2,"lengthMs":40}',
      "theme dark",
      "colours Sunset",
      "strip lens chat -lyrics -teachSounds -settings",
    ]);
  });

  it("are only made when called, not when listed", () => {
    const { bridge, set } = appBridgeTellingWhatIsSet();

    appSettingsCallsFor({ ...NOTHING_ASKED, theme: "light" }, bridge);

    expect(set).toEqual([]);
  });
});
