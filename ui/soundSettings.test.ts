import { describe, expect, it } from "vitest";

import type { SoundSettings } from "./bridge";
import {
  allAtDefault,
  CONTROLS,
  controlsOf,
  isAtDefault,
  moved,
  positionOf,
  putBack,
  readoutAt,
  valueAt,
  wavePicked,
  type SettingControl,
} from "./soundSettings";
import SOUND_DEFAULTS from "./testing/soundDefaults.json";

const defaults = SOUND_DEFAULTS as unknown as Record<string, SoundSettings | null>;
const flute = defaults["flute"] as SoundSettings;
const organ = defaults["organ"] as SoundSettings;
const control = (id: string) => CONTROLS.find((each) => each.id === id) as SettingControl;

const BOUNDS: Record<string, [number, number]> = {
  gain: [0, 1],
  sustainLevel: [0, 1],
  sineUnder: [0, 1],
  breath: [0, 1],
  attackS: [0.001, 10],
  decayS: [0.001, 10],
  releaseS: [0.001, 10],
  openingFadesS: [0.001, 10],
  settledCutoffHz: [20, 20_000],
  openingCutoffHz: [20, 20_000],
  vibratoDepth: [0, 0.05],
  apart: [0, 0.05],
  width: [0.01, 0.99],
  depth: [0, 10],
  ratio: [1, 8],
};

describe("the sound settings window's controls", () => {
  it("shows the wave's own settings and every other setting, for each sound", () => {
    expect(controlsOf(flute).map((each) => each.label)).toEqual([
      "FM depth",
      "FM ratio",
      "Loudness",
      "Attack",
      "Decay",
      "Sustain",
      "Release",
      "Brightness",
      "Start brightness",
      "Start fades",
      "Sine under",
      "Vibrato",
      "Breath",
    ]);
    expect(controlsOf(organ).slice(0, 5).map((each) => each.label)).toEqual(["Sine 1", "Sine 2", "Sine 3", "Sine 4", "Sine 6"]);
  });

  it("keeps every slider position within the core's bounds, from end to end", () => {
    for (const each of CONTROLS) {
      const bounds = BOUNDS[each.id] ?? [0, 1];
      for (let position = 0; position <= each.steps; position += 1) {
        const value = valueAt(each, position, each.low);
        expect(value, `${each.id} at ${position}`).toBeGreaterThanOrEqual(bounds[0]);
        expect(value, `${each.id} at ${position}`).toBeLessThanOrEqual(bounds[1]);
      }
      expect(valueAt(each, 0, each.low)).toBe(each.low);
      expect(valueAt(each, each.steps, each.low)).toBe(each.high);
    }
  });

  it("puts each sound's default under a slider position that gives the default back exactly", () => {
    for (const sound of Object.values(defaults)) {
      if (sound === null) continue;
      for (const each of controlsOf(sound)) {
        const value = each.read(sound) as number;
        expect(valueAt(each, positionOf(each, value), value), each.id).toBe(value);
      }
    }
  });

  it("moves a slider to a value near its position, and never stores a step off the default as the default", () => {
    const attack = control("attackS");
    const away = moved(attack, flute, flute, positionOf(attack, flute.attackS) + 10);

    expect(away.attackS).toBeGreaterThan(flute.attackS);
    expect(isAtDefault(attack, away, flute)).toBe(false);
    expect(positionOf(attack, away.attackS)).toBe(positionOf(attack, flute.attackS) + 10);
  });

  it("puts one setting back to its default and leaves the others as they are", () => {
    const tweaked = { ...flute, breath: 0.4, attackS: 0.2 };

    const back = putBack(control("breath"), tweaked, flute);

    expect(back).toEqual({ ...flute, attackS: 0.2 });
    expect(allAtDefault(back, flute)).toBe(false);
    expect(allAtDefault(putBack(control("attackS"), back, flute), flute)).toBe(true);
  });

  it("gives a newly picked wave the sound's own wave settings, or a plain start when the sound uses another wave", () => {
    const pulse = wavePicked(flute, flute, "pulse");

    expect(pulse.wave).toEqual({ type: "pulse", width: 0.5 });
    expect(allAtDefault(pulse, flute)).toBe(false);
    expect(wavePicked(pulse, flute, "fm")).toEqual(flute);
    expect(isAtDefault(control("width"), pulse, flute)).toBe(true);
  });

  it("reads a setting off the grid as it is, and any other position as what it would set", () => {
    const release = control("releaseS");
    const set = { ...flute, releaseS: 0.3 };
    const at = positionOf(release, 0.3);

    expect(readoutAt(release, set, flute, at)).toBe("300 ms");
    expect(readoutAt(release, set, flute, at + 1)).toBe(release.readout(valueAt(release, at + 1, flute.releaseS)));
  });

  it("reads each setting in words", () => {
    const readout = (id: string, value: number) => control(id).readout(value);

    expect(readout("gain", 0.24)).toBe("24%");
    expect(readout("attackS", 0.05)).toBe("50 ms");
    expect(readout("releaseS", 1.5)).toBe("1.50 s");
    expect(readout("settledCutoffHz", 2600)).toBe("2.6 kHz");
    expect(readout("openingCutoffHz", 350)).toBe("350 Hz");
    expect(readout("vibratoDepth", 0.004)).toBe("0.4%");
    expect(readout("ratio", 4)).toBe("4×");
  });
});
