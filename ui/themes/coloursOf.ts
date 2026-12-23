import { contrastRatio, hexToOklch, hueDistance, laidOver, oklabDistance, oklchToHex } from "./colour";
import type { ColourTheme, Contrast } from "./colourTheme";
import type { GalleryTheme } from "./gallery";
import { SOUND_TOKENS, TRACK_TOKENS, type Side, type ThemeTokens } from "./tokens";
import { APART, huesApart, KEPT_CLEAR_DEGREES, KICK_SHELL_SHARE, leastApart, LIT_SWITCH_SHARE, NOTE_AS_DRAWN, PLAINLY_APART, PROPOSED_AS_DRAWN, READABLE, SET_APART_FROM_ITS_GROUND, VISIBLE } from "./yardsticks";

type Lch = readonly [lightness: number, chroma: number, hue: number];
type Liked = readonly [from: number, to: number, liked: number];
type Kept = "meter" | "clipped" | "proposed" | "playhead" | "checkMark" | "accepted" | "setAside" | "bus";
type Step = "surface" | "raised" | "divider" | "gridLine" | "keyWhite" | "keyBlack" | "keyboardBlack" | "kitShell";

interface SideAnchors {
  towards: 1 | -1;
  background: number;
  backgroundPerDepth: number;
  steps: Record<Step, number>;
  text: number;
  muted: number;
  border: number;
  gridBar: number;
  keyboardWhite: number;
  discarded: number;
  kitSkin: number;
  onColour: number;
  accent: Liked;
  note: Liked;
  noteChroma: number;
  kept: Record<Kept, Lch>;
  trackLightness: readonly number[];
  trackChroma: number;
  lime: Lch;
  tan: Lch;
  cycleShare: number;
  cycleOffShare: number;
  cycleBarOffShare: number;
  rootLineShare: number;
}

const TRACK_HUES = [258, 61, 154, 91, 298, 190, 23, 355] as const;
const SOUND_FROM_TRACK = [0, 1, 2, 3, 4, 5, 6, null, 7, null] as const;

const ANCHORS: Record<Side, SideAnchors> = {
  dark: {
    towards: 1,
    background: 0.205,
    backgroundPerDepth: 0.07,
    steps: { surface: 0.039, raised: 0.08, divider: 0.129, gridLine: 0.06, keyWhite: 0.101, keyBlack: 0.022, keyboardBlack: -0.027, kitShell: 0.16 },
    text: 0.928,
    muted: 0.699,
    border: 0.57,
    gridBar: 0.501,
    keyboardWhite: 0.748,
    discarded: 0.647,
    kitSkin: 0.892,
    onColour: 0.155,
    accent: [0.6, 0.9, 0.72],
    note: [0.6, 0.88, 0.76],
    noteChroma: 0.107,
    kept: {
      meter: [0.781, 0.149, 154],
      clipped: [0.673, 0.215, 25],
      proposed: [0.84, 0.148, 142],
      playhead: [0.88, 0.135, 86],
      checkMark: [0.821, 0.149, 72],
      accepted: [0.715, 0.086, 254],
      setAside: [0.772, 0.131, 77],
      bus: [0.729, 0.141, 258],
    },
    trackLightness: [0.697, 0.785, 0.781, 0.879, 0.724, 0.781, 0.712, 0.756],
    trackChroma: 0.165,
    lime: [0.85, 0.178, 123],
    tan: [0.763, 0.076, 70],
    cycleShare: 0.12,
    cycleOffShare: 0.1,
    cycleBarOffShare: 0.45,
    rootLineShare: 0.55,
  },
  light: {
    towards: -1,
    background: 0.962,
    backgroundPerDepth: 0.03,
    steps: { surface: 0.029, raised: -0.027, divider: -0.097, gridLine: -0.043, keyWhite: 0.029, keyBlack: -0.073, keyboardBlack: -0.61, kitShell: -0.262 },
    text: 0.231,
    muted: 0.5,
    border: 0.617,
    gridBar: 0.657,
    keyboardWhite: 0.923,
    discarded: 0.594,
    kitSkin: 1,
    onColour: 0.995,
    accent: [0.24, 0.64, 0.588],
    note: [0.24, 0.62, 0.56],
    noteChroma: 0.098,
    kept: {
      meter: [0.529, 0.136, 148],
      clipped: [0.577, 0.207, 27],
      proposed: [0.591, 0.156, 147],
      playhead: [0.679, 0.142, 76],
      checkMark: [0.593, 0.152, 52],
      accepted: [0.537, 0.117, 255],
      setAside: [0.567, 0.127, 65],
      bus: [0.527, 0.166, 260],
    },
    trackLightness: [0.546, 0.597, 0.559, 0.581, 0.542, 0.572, 0.564, 0.568],
    trackChroma: 0.2,
    lime: [0.566, 0.178, 123],
    tan: [0.534, 0.084, 70],
    cycleShare: 0.1,
    cycleOffShare: 0.08,
    cycleBarOffShare: 0.4,
    rootLineShare: 0.5,
  },
};

interface Lines {
  text: number;
  quiet: number;
  word: number;
  mark: number;
  bar: number;
}

const LINES: Record<Contrast, Lines> = {
  normal: { text: 7, quiet: READABLE, word: READABLE, mark: VISIBLE, bar: 2 },
  bolder: { text: 12, quiet: 7, word: 7, mark: READABLE, bar: VISIBLE },
};

const GREY_CHROMA = 0.003;
const CHROMA_AT_FULL_COLOUR = 0.05;
const ACCENT_CHROMA_AT_FULL_STRENGTH = 0.21;
const INK_SHARE_OF_TINT = 0.45;
const QUIET_SHARE_OF_TINT = 0.9;
const KIT_SKIN_SHARE_OF_TINT = 0.5;
const GHOST_SHARE = 0.35;
const REACH_STEP = 0.004;
const HOLD_APART_STEP = 0.008;
const HOLD_APART_STEPS = 60;
const SEARCH_STEP = 0.01;
const LIGHTNESS_AWAY_COSTS = 0.25;
const HUE_TURN = 2;
const ANY_LIGHTNESS = [0.1, 0.99] as const;

type Holds = (colour: string) => boolean;
type Shade = (lightness: number) => string;

const everyOne =
  (...holds: Holds[]): Holds =>
  (colour) =>
    holds.every((each) => each(colour));

const standsOff =
  (grounds: readonly string[], ratio: number): Holds =>
  (colour) =>
    grounds.every((ground) => contrastRatio(colour, ground) >= ratio);

const carries =
  (ink: string, ratio: number, grounds: readonly string[], strength: number): Holds =>
  (colour) =>
    contrastRatio(ink, colour) >= ratio && grounds.every((ground) => contrastRatio(ink, laidOver(colour, strength, ground)) >= ratio);

const drawnStandsOff =
  (grounds: readonly string[], strength: number, ratio: number): Holds =>
  (colour) =>
    grounds.every((ground) => contrastRatio(laidOver(colour, strength, ground), ground) >= ratio);

const clearOf =
  (others: readonly string[]): Holds =>
  (colour) =>
    others.every((other) => leastApart(colour, other) >= APART);

const plainlyNot =
  (others: readonly string[]): Holds =>
  (colour) =>
    others.every((other) => oklabDistance(colour, other) >= PLAINLY_APART);

const hueKeptClearOf =
  (others: readonly string[]): Holds =>
  (colour) =>
    others.every((other) => huesApart(colour, other) >= KEPT_CLEAR_DEGREES);

function reach(shade: Shade, from: number, towards: 1 | -1, holds: Holds): string {
  for (let lightness = from; lightness >= 0 && lightness <= 1; lightness += towards * REACH_STEP) {
    const colour = shade(lightness);
    if (holds(colour)) return colour;
  }
  return shade(towards === 1 ? 1 : 0);
}

function heldApart(colour: string, shade: Shade, from: number, holds: Holds): string {
  if (holds(colour)) return colour;
  for (let step = 1; step <= HOLD_APART_STEPS; step += 1) {
    for (const side of [1, -1]) {
      const tried = shade(from + side * HOLD_APART_STEP * step);
      if (holds(tried)) return tried;
    }
  }
  return colour;
}

function bestShade(shade: Shade, [from, to, liked]: Liked, chromaOf: (colour: string) => number, holds: Holds): string | null {
  let best: { colour: string; score: number } | null = null;
  for (let lightness = from; lightness <= to + SEARCH_STEP / 2; lightness += SEARCH_STEP) {
    const colour = shade(lightness);
    if (!holds(colour)) continue;
    const score = chromaOf(colour) - Math.abs(lightness - liked) * LIGHTNESS_AWAY_COSTS;
    if (best === null || score > best.score) best = { colour, score };
  }
  return best?.colour ?? null;
}

interface Found {
  colour: string;
  turnedBy: number;
}

function nearestHue(hue: number, at: (hue: number) => string | null): Found | null {
  for (let turn = 0; turn <= 180; turn += HUE_TURN) {
    for (const side of turn === 0 ? [1] : [1, -1]) {
      const colour = at(hue + side * turn);
      if (colour !== null) return { colour, turnedBy: turn };
    }
  }
  return null;
}

const firstFound = (searches: readonly (() => Found | null)[]): Found | null => searches.reduce<Found | null>((found, search) => found ?? search(), null);

export type Reserved = "the warning red" | "the proposal green";
export type Turned = { what: "accent"; by: number; awayFrom: Reserved } | { what: "note"; by: number };

const nearerReserved = (hue: number, { kept }: SideAnchors): Reserved => (hueDistance(hue, kept.clipped[2]) <= hueDistance(hue, kept.proposed[2]) ? "the warning red" : "the proposal green");

export interface ThemeColours {
  tokens: ThemeTokens;
  turned: Turned[];
}

const seeThrough = (hex: string, share: number) => `rgb(${[1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(" ")} / ${share})`;

export function coloursOf(theme: ColourTheme, side: Side): ThemeColours {
  const anchors = ANCHORS[side];
  const lines = LINES[theme.contrast];
  const { towards } = anchors;
  const tintChroma = GREY_CHROMA + (theme.backgroundColour / 100) * CHROMA_AT_FULL_COLOUR;
  const tinted =
    (share: number): Shade =>
    (lightness) =>
      oklchToHex({ l: lightness, c: tintChroma * share, h: theme.backgroundHue });
  const neutral = tinted(1);
  const ink = tinted(INK_SHARE_OF_TINT);
  const of =
    ([, chroma, hue]: Lch): Shade =>
    (lightness) =>
      oklchToHex({ l: lightness, c: chroma, h: hue });

  const backgroundLightness = anchors.background + (theme.depth / 100) * anchors.backgroundPerDepth;
  const stepped = (step: Step) => neutral(Math.min(1, backgroundLightness + anchors.steps[step]));
  const bg = neutral(backgroundLightness);
  const surface = stepped("surface");
  const raised = stepped("raised");
  const keyWhite = stepped("keyWhite");
  const keyBlack = stepped("keyBlack");
  const keyboardBlack = stepped("keyboardBlack");
  const kitShell = stepped("kitShell");
  const panels = [bg, surface, raised];
  const rows = [keyWhite, keyBlack];
  const everywhere = [...panels, ...rows];

  const onColour = ink(anchors.onColour);
  const asWord = standsOff(panels, lines.word);
  const asMark = standsOff(panels, lines.mark);
  const onTheGrid = standsOff(rows, lines.mark);

  const keptAt = (name: Kept, holds: Holds) => reach(of(anchors.kept[name]), anchors.kept[name][0], towards, holds);
  const keptApart = (name: Kept, colour: string, holds: Holds) => heldApart(colour, of(anchors.kept[name]), anchors.kept[name][0], holds);

  const proposed = keptAt("proposed", everyOne(asWord, onTheGrid, drawnStandsOff(rows, PROPOSED_AS_DRAWN, VISIBLE)));
  const accepted = keptAt("accepted", asWord);
  const bus = keptAt("bus", asWord);
  const playhead = keptAt("playhead", everyOne(asMark, onTheGrid));
  const checkMark = keptAt("checkMark", everyOne(asMark, onTheGrid));
  const clipped = keptAt("clipped", asWord);
  const meter = keptApart("meter", keptAt("meter", asMark), everyOne(asMark, clearOf([clipped]), plainlyNot([clipped])));
  const setAside = keptApart("setAside", keptAt("setAside", asWord), everyOne(asWord, clearOf([proposed, accepted])));
  const discardedHolds = everyOne(asWord, clearOf([proposed, accepted, setAside]));
  const discarded = heldApart(reach(neutral, anchors.discarded, towards, asWord), neutral, anchors.discarded, discardedHolds);

  const chosenOrPlayed = everyOne(onTheGrid, drawnStandsOff(rows, NOTE_AS_DRAWN, VISIBLE), carries(onColour, READABLE, rows, NOTE_AS_DRAWN));
  const accentChroma = ACCENT_CHROMA_AT_FULL_STRENGTH * (theme.accentStrength / 100);
  const accentShade = (hue: number): Shade => of([0, accentChroma, hue]);
  const accentWorks = everyOne(asWord, chosenOrPlayed);
  const reserved = [clipped, proposed];
  const chromaOf = (colour: string) => hexToOklch(colour).c;
  const accentSearch = (range: Liked, holds: Holds) => () => nearestHue(theme.accentHue, (hue) => bestShade(accentShade(hue), range, chromaOf, holds));
  const anyAccent: Liked = [ANY_LIGHTNESS[0], ANY_LIGHTNESS[1], anchors.accent[2]];
  const accentFound = firstFound([
    accentSearch(anchors.accent, everyOne(accentWorks, clearOf(reserved), plainlyNot([proposed]), hueKeptClearOf(reserved))),
    accentSearch(anyAccent, everyOne(accentWorks, clearOf(reserved), plainlyNot([proposed]), hueKeptClearOf(reserved))),
    accentSearch(anyAccent, everyOne(accentWorks, clearOf(reserved), hueKeptClearOf(reserved))),
  ]);
  const accent = accentFound?.colour ?? reach(accentShade(theme.accentHue), anchors.accent[2], towards, accentWorks);

  const noteShade = (hue: number): Shade => of([0, anchors.noteChroma, hue]);
  const noteSearch = (range: Liked, holds: Holds) => () => nearestHue(theme.noteHue, (hue) => bestShade(noteShade(hue), range, chromaOf, holds));
  const anyNote: Liked = [ANY_LIGHTNESS[0], ANY_LIGHTNESS[1], anchors.note[2]];
  const noteApart = everyOne(chosenOrPlayed, clearOf([accent, proposed]), plainlyNot([accent, proposed]), hueKeptClearOf([proposed]));
  const noteFound = firstFound([noteSearch(anchors.note, noteApart), noteSearch(anyNote, noteApart)]);
  const note = noteFound?.colour ?? reach(noteShade(theme.noteHue), anchors.note[2], towards, chosenOrPlayed);

  const litSwitches = panels.map((panel) => laidOver(accent, LIT_SWITCH_SHARE, panel));
  const text = reach(ink, anchors.text, towards, standsOff([...everywhere, ...litSwitches, laidOver(kitShell, KICK_SHELL_SHARE, surface)], lines.text));
  const muted = reach(tinted(QUIET_SHARE_OF_TINT), anchors.muted, towards, standsOff([...panels, ...litSwitches], lines.quiet));
  const border = reach(neutral, anchors.border, towards, asMark);
  const keyboardWhite = reach(neutral, anchors.keyboardWhite, towards, everyOne(standsOff([keyboardBlack], VISIBLE), standsOff([surface], SET_APART_FROM_ITS_GROUND)));

  const trackShade = (place: number): Shade => of([0, anchors.trackChroma, TRACK_HUES[place]]);
  const tracks = TRACK_HUES.map((_, place) => reach(trackShade(place), anchors.trackLightness[place], towards, asMark));
  const ofItsOwn = [reach(of(anchors.lime), anchors.lime[0], towards, asMark), reach(of(anchors.tan), anchors.tan[0], towards, asMark)];
  const sounds = SOUND_FROM_TRACK.map((track, place) => (track === null ? ofItsOwn[place === 7 ? 0 : 1] : tracks[track]));

  const turned: Turned[] = [
    ...(accentFound && accentFound.turnedBy > 0 ? [{ what: "accent" as const, by: accentFound.turnedBy, awayFrom: nearerReserved(theme.accentHue, anchors) }] : []),
    ...(noteFound && noteFound.turnedBy > 0 ? [{ what: "note" as const, by: noteFound.turnedBy }] : []),
  ];

  const tokens: ThemeTokens = {
    "--bg": bg,
    "--surface": surface,
    "--surface-raised": raised,
    "--border": border,
    "--divider": stepped("divider"),
    "--text": text,
    "--text-muted": muted,
    "--switch-off-border": muted,
    "--accent": accent,
    "--accent-text": onColour,
    "--bus": bus,
    "--grid-line": stepped("gridLine"),
    "--grid-bar-line": reach(neutral, anchors.gridBar, towards, standsOff(rows, lines.bar)),
    "--key-white": keyWhite,
    "--key-black": keyBlack,
    "--keyboard-white": keyboardWhite,
    "--keyboard-black": keyboardBlack,
    "--note": note,
    "--note-selected": accent,
    "--note-proposed": proposed,
    "--note-lyric": onColour,
    "--check-mark": checkMark,
    "--card-accepted": accepted,
    "--card-set-aside": setAside,
    "--card-discarded": discarded,
    "--playhead": playhead,
    "--recording": clipped,
    "--meter": meter,
    "--meter-clipped": clipped,
    "--scale-marker": bus,
    ...(Object.fromEntries(SOUND_TOKENS.map((token, place) => [token, sounds[place]])) as Record<(typeof SOUND_TOKENS)[number], string>),
    ...(Object.fromEntries(TRACK_TOKENS.map((token, place) => [token, tracks[place]])) as Record<(typeof TRACK_TOKENS)[number], string>),
    "--kit-skin": tinted(KIT_SKIN_SHARE_OF_TINT)(anchors.kitSkin),
    "--kit-shell": kitShell,
    "--note-ghost": seeThrough(note, GHOST_SHARE),
    "--cycle-region": seeThrough(accent, anchors.cycleShare),
    "--cycle-region-off": seeThrough(muted, anchors.cycleOffShare),
    "--cycle-bar-off": seeThrough(muted, anchors.cycleBarOffShare),
    "--scale-root-line": seeThrough(bus, anchors.rootLineShare),
  };
  return { tokens, turned };
}

const THE_STYLESHEETS_OWN: Partial<ThemeTokens> = {};

export const galleryColours = (pick: GalleryTheme, side: Side): Partial<ThemeTokens> => (pick.theme === null ? THE_STYLESHEETS_OWN : coloursOf(pick.theme, side).tokens);
