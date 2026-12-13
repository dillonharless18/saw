import type { ProjectView, SoundSettings, SoundView, TrackId, TrackView, Wave } from "./bridge";
import RANGES from "./soundSettingRanges.json";
import { editsSoundSettings, soundOf } from "./soundMenu";
import { trackOf } from "./tracks";

export type WaveKind = Wave["type"];

export const WAVE_KINDS: readonly { kind: WaveKind; name: string }[] = [
  { kind: "saw", name: "Saw" },
  { kind: "twoSaws", name: "Two saws" },
  { kind: "pulse", name: "Pulse" },
  { kind: "fm", name: "FM" },
  { kind: "sines", name: "Sines" },
];

const STARTING_WAVES: Record<WaveKind, Wave> = {
  saw: { type: "saw" },
  twoSaws: { type: "twoSaws", apart: 0.005 },
  pulse: { type: "pulse", width: 0.5 },
  fm: { type: "fm", depth: 1, ratio: 1 },
  sines: { type: "sines", levels: [1, 0.5, 0.3, 0.2, 0.1] },
};

export type ControlGroup = "Wave" | "Shape" | "Tone" | "Movement";

export const CONTROL_GROUPS: readonly ControlGroup[] = ["Wave", "Shape", "Tone", "Movement"];

export interface SettingControl {
  id: string;
  group: ControlGroup;
  label: string;
  about: string;
  low: number;
  high: number;
  steps: number;
  scale: "linear" | "log";
  read(settings: SoundSettings): number | null;
  write(settings: SoundSettings, value: number): SoundSettings;
  readout(value: number): string;
}

const percent = (value: number) => `${Math.round(value * 100)}%`;
const finePercent = (value: number) => `${(value * 100).toFixed(1)}%`;
const time = (seconds: number) => (seconds < 1 ? `${Math.round(seconds * 1000)} ms` : `${seconds.toFixed(2)} s`);
const pitch = (hz: number) => (hz < 1000 ? `${Math.round(hz)} Hz` : `${(hz / 1000).toFixed(1)} kHz`);

type Field = Exclude<keyof SoundSettings, "wave">;

type Range = Pick<SettingControl, "low" | "high" | "steps" | "scale" | "readout">;

const range = ([low, high]: number[], steps: number, scale: Range["scale"], readout: Range["readout"]): Range => ({ low, high, steps, scale, readout });

const SHARE = range(RANGES.share, 100, "linear", percent);
const SECONDS = range(RANGES.seconds, 120, "log", time);
const HERTZ = range(RANGES.hertz, 120, "log", pitch);
const APART = range(RANGES.apart, 100, "linear", finePercent);
const VIBRATO = range(RANGES.vibrato, 100, "linear", finePercent);
const WIDTH = range(RANGES.width, 98, "linear", percent);
const DEPTH = range(RANGES.depth, 100, "linear", (v) => v.toFixed(1));
const RATIO = range(RANGES.ratio, 7, "linear", (v) => `${v}\u00d7`);

function field(id: Field, group: ControlGroup, label: string, about: string, range: Range): SettingControl {
  return {
    id,
    group,
    label,
    about,
    ...range,
    read: (settings) => settings[id],
    write: (settings, value) => ({ ...settings, [id]: value }),
  };
}

function waveField<Kind extends WaveKind>(
  kind: Kind,
  id: string,
  label: string,
  about: string,
  range: Range,
  get: (wave: Extract<Wave, { type: Kind }>) => number,
  set: (wave: Extract<Wave, { type: Kind }>, value: number) => Wave,
): SettingControl {
  const ofKind = (wave: Wave): wave is Extract<Wave, { type: Kind }> => wave.type === kind;
  return {
    id,
    group: "Wave",
    label,
    about,
    ...range,
    read: (settings) => (ofKind(settings.wave) ? get(settings.wave) : null),
    write: (settings, value) => (ofKind(settings.wave) ? { ...settings, wave: set(settings.wave, value) } : settings),
  };
}

const HARMONICS = [1, 2, 3, 4, 6];

const sineLevel = (place: number) =>
  waveField(
    "sines",
    `sine${HARMONICS[place]}`,
    `Sine ${HARMONICS[place]}`,
    place === 0 ? "How loud the sine at the note's own pitch is" : `How loud the sine at ${HARMONICS[place]} times the note's pitch is`,
    SHARE,
    (wave) => wave.levels[place],
    (wave, value) => ({ ...wave, levels: wave.levels.map((level, at) => (at === place ? value : level)) }),
  );

export const CONTROLS: readonly SettingControl[] = [
  waveField("twoSaws", "apart", "Apart", "How far apart the two saws are tuned, which makes the sound wider", APART, (w) => w.apart, (w, apart) => ({ ...w, apart })),
  waveField("pulse", "width", "Width", "How wide the pulse is: 50% is hollow, narrower is thinner and buzzier", WIDTH, (w) => w.width, (w, width) => ({ ...w, width })),
  waveField("fm", "depth", "FM depth", "How much the second wave bends the first: more is brighter and more metallic", DEPTH, (w) => w.depth, (w, depth) => ({ ...w, depth })),
  waveField("fm", "ratio", "FM ratio", "How many times faster the second wave runs than the note: higher is more bell-like", RATIO, (w) => w.ratio, (w, ratio) => ({ ...w, ratio })),
  ...HARMONICS.map((_, place) => sineLevel(place)),
  field("gain", "Shape", "Loudness", "How loud the sound plays, before the track's own volume", SHARE),
  field("attackS", "Shape", "Attack", "How long a note takes to reach full loudness", SECONDS),
  field("decayS", "Shape", "Decay", "How long a note takes to fall from full loudness to its sustain", SECONDS),
  field("sustainLevel", "Shape", "Sustain", "How loud a held note stays after its decay", SHARE),
  field("releaseS", "Shape", "Release", "How long a note takes to fade once it ends", SECONDS),
  field("settledCutoffHz", "Tone", "Brightness", "How bright the sound is once a note has settled", HERTZ),
  field("openingCutoffHz", "Tone", "Start brightness", "How bright a note is at its start, before it settles", HERTZ),
  field("openingFadesS", "Tone", "Start fades", "How long the start brightness takes to settle", SECONDS),
  field("sineUnder", "Tone", "Sine under", "A pure sine an octave down, under the sound", SHARE),
  field("vibratoDepth", "Movement", "Vibrato", "How far the pitch wavers", VIBRATO),
  field("breath", "Movement", "Breath", "How much breath noise is in the sound", SHARE),
];

export const controlsOf = (settings: SoundSettings): SettingControl[] => CONTROLS.filter((control) => control.read(settings) !== null);

const toFourFigures = (value: number) => Number(value.toPrecision(4));

const clamped = (control: SettingControl, value: number) => Math.min(control.high, Math.max(control.low, value));

export function positionOf(control: SettingControl, value: number): number {
  const along =
    control.scale === "log"
      ? Math.log(value / control.low) / Math.log(control.high / control.low)
      : (value - control.low) / (control.high - control.low);
  return Math.min(control.steps, Math.max(0, Math.round(along * control.steps)));
}

export function valueAt(control: SettingControl, position: number, byDefault: number): number {
  if (position === positionOf(control, byDefault)) return byDefault;
  const along = position / control.steps;
  const value =
    control.scale === "log"
      ? control.low * (control.high / control.low) ** along
      : control.low + along * (control.high - control.low);
  return clamped(control, toFourFigures(value));
}

const waveOfKind = (kind: WaveKind, defaults: SoundSettings): Wave => (defaults.wave.type === kind ? defaults.wave : STARTING_WAVES[kind]);

export const defaultsAlike = (settings: SoundSettings, defaults: SoundSettings): SoundSettings => ({
  ...defaults,
  wave: waveOfKind(settings.wave.type, defaults),
});

export function defaultOf(control: SettingControl, settings: SoundSettings, defaults: SoundSettings): number {
  return control.read(defaultsAlike(settings, defaults)) ?? control.low;
}

export const isAtDefault = (control: SettingControl, settings: SoundSettings, defaults: SoundSettings) =>
  control.read(settings) === defaultOf(control, settings, defaults);

export const putBack = (control: SettingControl, settings: SoundSettings, defaults: SoundSettings): SoundSettings =>
  control.write(settings, defaultOf(control, settings, defaults));

export const moved = (control: SettingControl, settings: SoundSettings, defaults: SoundSettings, position: number): SoundSettings =>
  control.write(settings, valueAt(control, position, defaultOf(control, settings, defaults)));

export function readoutAt(control: SettingControl, settings: SoundSettings, defaults: SoundSettings, position: number): string {
  const now = control.read(settings) ?? control.low;
  if (position === positionOf(control, now)) return control.readout(now);
  return control.readout(control.read(moved(control, settings, defaults, position)) ?? now);
}

export const wavePicked = (settings: SoundSettings, defaults: SoundSettings, kind: WaveKind): SoundSettings => ({
  ...settings,
  wave: waveOfKind(kind, defaults),
});

export const allAtDefault = (settings: SoundSettings, defaults: SoundSettings) =>
  settings.wave.type === defaults.wave.type && controlsOf(settings).every((control) => isAtDefault(control, settings, defaults));

export interface SoundWindowShown {
  track: TrackView;
  settings: SoundSettings;
  sound: SoundView;
  defaults: SoundSettings;
}

export function soundWindowOf(project: ProjectView | null, trackId: TrackId | null): SoundWindowShown | null {
  const track = project && trackOf(project, trackId);
  const sound = track && soundOf(track, project.sounds);
  if (!track || !sound?.defaults || !editsSoundSettings(track) || track.soundSettings === null) return null;
  return { track, settings: track.soundSettings, sound, defaults: sound.defaults };
}
