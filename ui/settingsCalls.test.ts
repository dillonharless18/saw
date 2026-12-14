import { describe, expect, it } from "vitest";

import { settingsCallsFor, type SettingsBridge } from "./settingsCalls";
import { project } from "./testing/rollFixture";
import type { ViewPlan } from "./viewChange";

const NOTHING_ASKED: ViewPlan = {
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
  settings: [],
  done: [],
};

function bridgeTellingWhatIsSet() {
  const set: string[] = [];
  const told = (what: string) => {
    set.push(what);
    return Promise.resolve(project);
  };
  const bridge: SettingsBridge = {
    setOthersShown: (shown) => told(`othersShown ${shown}`),
    setRecordInput: (input) => told(`recordInput ${input}`),
    setKeySnap: (on) => told(`keySnap ${on}`),
    setMetronome: (on) => told(`metronome ${on}`),
    setCountIn: (on) => told(`countIn ${on}`),
    setRecordSnap: (on) => told(`recordSnap ${on}`),
    setClipsShown: (shown) => told(`clipsShown ${shown}`),
    setSoundMenus: (shown) => told(`soundMenus ${shown}`),
    setGrid: (ticks) => told(`grid ${ticks}`),
    setTrackSetting: (trackId, setting) => told(`track ${trackId} ${JSON.stringify(setting)}`),
  };
  return { bridge, set };
}

async function setInTurn(plan: ViewPlan) {
  const { bridge, set } = bridgeTellingWhatIsSet();
  for (const call of settingsCallsFor(plan, bridge)) await call();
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
      'track 2 {"type":"muted","on":true}',
      'track 1 {"type":"soloed","on":false}',
    ]);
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
