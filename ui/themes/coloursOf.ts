import { TRACK_COLOURS, type TrackColour } from "../trackColours";
import { contrastRatio, hexToOklch, laidOver, oklabDistance, oklchToHex, screenParts } from "./colour";
import type { ColourTheme, Contrast } from "./colourTheme";
import { SOUND_TOKENS, trackToken, type ColourTokens, type Side } from "./tokens";
import {
  APART,
  BOLDLY_READABLE,
  COUNTABLE,
  EASILY_READABLE,
  huesApart,
  KEPT_CLEAR_DEGREES,
  KICK_SHELL_SHARE,
  leastApart,
  LIT_SWITCH_SHARE,
  NOTE_AS_DRAWN,
  PLAINLY_APART,
  PROPOSED_AS_DRAWN,
  READABLE,
  SET_APART_FROM_ITS_GROUND,
  VISIBLE,
} from "./yardsticks";

type Anchor = readonly [lightness: number, chroma: number, hue: number];
type Kept = "meter" | "clipped" | "proposed" | "playhead" | "checkMark" | "accepted" | "setAside" | "bus";
type Step = "surface" | "raised" | "divider" | "gridLine" | "keyWhite" | "keyBlack" | "keyboardBlack" | "kitShell";
type SoundOfItsOwn = "lime" | "sand";

interface LightnessRange {
  from: number;
  to: number;
  liked: number;
}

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
  accent: LightnessRange;
  note: LightnessRange;
  noteChroma: number;
  kept: Record<Kept, Anchor>;
  trackLightness: Record<TrackColour, number>;
  trackChroma: number;
  soundsOfTheirOwn: Record<SoundOfItsOwn, Anchor>;
  cycleShare: number;
  cycleOffShare: number;
  cycleBarOffShare: number;
  rootLineShare: number;
}

const TRACK_HUES: Record<TrackColour, number> = { blue: 258, orange: 61, green: 154, yellow: 91, purple: 298, teal: 190, red: 23, pink: 355 };
const SOUNDS: readonly (TrackColour | SoundOfItsOwn)[] = ["blue", "orange", "green", "yellow", "purple", "teal", "red", "lime", "pink", "sand"];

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
    accent: { from: 0.6, to: 0.9, liked: 0.72 },
    note: { from: 0.6, to: 0.88, liked: 0.76 },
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
    trackLightness: { blue: 0.697, orange: 0.785, green: 0.781, yellow: 0.879, purple: 0.724, teal: 0.781, red: 0.712, pink: 0.756 },
    trackChroma: 0.165,
    soundsOfTheirOwn: { lime: [0.85, 0.178, 123], sand: [0.763, 0.076, 70] },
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
    accent: { from: 0.24, to: 0.64, liked: 0.588 },
    note: { from: 0.24, to: 0.62, liked: 0.56 },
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
    trackLightness: { blue: 0.546, orange: 0.597, green: 0.559, yellow: 0.581, purple: 0.542, teal: 0.572, red: 0.564, pink: 0.568 },
    trackChroma: 0.2,
    soundsOfTheirOwn: { lime: [0.566, 0.178, 123], sand: [0.534, 0.084, 70] },
    cycleShare: 0.1,
    cycleOffShare: 0.08,
    cycleBarOffShare: 0.4,
    rootLineShare: 0.5,
  },
};

interface RatiosHeld {
  text: number;
  quiet: number;
  mark: number;
  bar: number;
}

const RATIOS_HELD: Record<Contrast, RatiosHeld> = {
  normal: { text: EASILY_READABLE, quiet: READABLE, mark: VISIBLE, bar: COUNTABLE },
  bolder: { text: BOLDLY_READABLE, quiet: EASILY_READABLE, mark: READABLE, bar: VISIBLE },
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
const HALF_THE_WHEEL = 180;
const TURNED_TO_KEEP_ITS_COLOUR_UP_TO = 30;
const KEEPS_ITS_COLOUR_AT = 0.7;
const ANY_LIGHTNESS = { from: 0.1, to: 0.99 };

type Holds = (colour: string) => boolean;
type Shade = (lightness: number) => string;

const shadeOf =
  (chroma: number, hue: number): Shade =>
  (lightness) =>
    oklchToHex({ l: lightness, c: chroma, h: hue });

const shadeOfAnchor = ([, chroma, hue]: Anchor): Shade => shadeOf(chroma, hue);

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

const chromaOf = (colour: string) => hexToOklch(colour).c;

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

function bestShade(shade: Shade, { from, to, liked }: LightnessRange, holds: Holds): string | null {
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

function nearestHue(hue: number, upTo: number, at: (hue: number) => string | null): Found | null {
  for (let turn = 0; turn <= upTo; turn += HUE_TURN) {
    for (const side of turn === 0 || turn === HALF_THE_WHEEL ? [1] : [1, -1]) {
      const colour = at(hue + side * turn);
      if (colour !== null) return { colour, turnedBy: turn };
    }
  }
  return null;
}

function fullestChroma(shade: Shade, { from, to }: LightnessRange, works: Holds): number {
  let fullest = 0;
  for (let lightness = from; lightness <= to + SEARCH_STEP / 2; lightness += SEARCH_STEP) {
    const colour = shade(lightness);
    if (works(colour)) fullest = Math.max(fullest, chromaOf(colour));
  }
  return fullest;
}

interface Asked {
  works: Holds;
  staysClear: Holds;
}

function withItsColour(shade: Shade, within: LightnessRange, { works, staysClear }: Asked): string | null {
  const best = bestShade(shade, within, everyOne(works, staysClear));
  return best !== null && chromaOf(best) >= KEEPS_ITS_COLOUR_AT * fullestChroma(shade, within, works) ? best : null;
}

function sought(hue: number, chroma: number, liked: LightnessRange, asked: Asked): Found | null {
  const turned = (turnedTo: number) => shadeOf(chroma, turnedTo);
  const holds = everyOne(asked.works, asked.staysClear);
  return (
    nearestHue(hue, TURNED_TO_KEEP_ITS_COLOUR_UP_TO, (turnedTo) => withItsColour(turned(turnedTo), liked, asked)) ??
    nearestHue(hue, HALF_THE_WHEEL, (turnedTo) => bestShade(turned(turnedTo), liked, holds)) ??
    nearestHue(hue, HALF_THE_WHEEL, (turnedTo) => bestShade(turned(turnedTo), { ...ANY_LIGHTNESS, liked: liked.liked }, holds))
  );
}

export interface Turned {
  what: "accent" | "note";
  by: number;
}

export interface WorkedOut {
  tokens: ColourTokens;
  turned: Turned[];
}

const seeThrough = (hex: string, share: number) => `rgb(${screenParts(hex).join(" ")} / ${share})`;

interface Grounds {
  tinted: (share: number) => Shade;
  neutral: Shade;
  bg: string;
  surface: string;
  raised: string;
  divider: string;
  gridLine: string;
  keyWhite: string;
  keyBlack: string;
  keyboardBlack: string;
  kitShell: string;
  panels: readonly string[];
  rows: readonly string[];
  onColour: string;
}

function groundsOf(theme: ColourTheme, anchors: SideAnchors): Grounds {
  const tintChroma = GREY_CHROMA + (theme.backgroundColour / 100) * CHROMA_AT_FULL_COLOUR;
  const tinted = (share: number) => shadeOf(tintChroma * share, theme.backgroundHue);
  const neutral = tinted(1);
  const backgroundLightness = anchors.background + (theme.depth / 100) * anchors.backgroundPerDepth;
  const stepped = (step: Step) => neutral(backgroundLightness + anchors.steps[step]);
  const bg = neutral(backgroundLightness);
  const surface = stepped("surface");
  const raised = stepped("raised");
  const keyWhite = stepped("keyWhite");
  const keyBlack = stepped("keyBlack");
  return {
    tinted,
    neutral,
    bg,
    surface,
    raised,
    divider: stepped("divider"),
    gridLine: stepped("gridLine"),
    keyWhite,
    keyBlack,
    keyboardBlack: stepped("keyboardBlack"),
    kitShell: stepped("kitShell"),
    panels: [bg, surface, raised],
    rows: [keyWhite, keyBlack],
    onColour: tinted(INK_SHARE_OF_TINT)(anchors.onColour),
  };
}

interface Lines {
  asWord: Holds;
  asMark: Holds;
  onTheGrid: Holds;
}

const linesOn = ({ panels, rows }: Grounds, held: RatiosHeld): Lines => ({
  asWord: standsOff(panels, READABLE),
  asMark: standsOff(panels, held.mark),
  onTheGrid: standsOff(rows, held.mark),
});

function keptColoursOf(anchors: SideAnchors, { neutral, rows, onColour }: Grounds, { asWord, asMark, onTheGrid }: Lines): Record<Kept | "discarded", string> {
  const { towards, kept } = anchors;
  const keptAt = (name: Kept, holds: Holds) => reach(shadeOfAnchor(kept[name]), kept[name][0], towards, holds);
  const keptApart = (name: Kept, colour: string, holds: Holds) => heldApart(colour, shadeOfAnchor(kept[name]), kept[name][0], holds);
  const proposed = keptAt("proposed", everyOne(asWord, standsOff(rows, READABLE), drawnStandsOff(rows, PROPOSED_AS_DRAWN, VISIBLE), carries(onColour, READABLE, rows, PROPOSED_AS_DRAWN)));
  const accepted = keptAt("accepted", asWord);
  const clipped = keptAt("clipped", asWord);
  const setAside = keptApart("setAside", keptAt("setAside", asWord), everyOne(asWord, clearOf([proposed, accepted])));
  return {
    proposed,
    accepted,
    clipped,
    setAside,
    bus: keptAt("bus", asWord),
    playhead: keptAt("playhead", everyOne(asMark, onTheGrid)),
    checkMark: keptAt("checkMark", everyOne(asMark, onTheGrid)),
    meter: keptApart("meter", keptAt("meter", asMark), everyOne(asMark, clearOf([clipped]), plainlyNot([clipped]))),
    discarded: heldApart(reach(neutral, anchors.discarded, towards, asWord), neutral, anchors.discarded, everyOne(asWord, clearOf([proposed, accepted, setAside]))),
  };
}

const playedOrChosen = ({ rows, onColour }: Grounds, { onTheGrid }: Lines): Holds =>
  everyOne(onTheGrid, drawnStandsOff(rows, NOTE_AS_DRAWN, VISIBLE), carries(onColour, READABLE, rows, NOTE_AS_DRAWN));

function accentOf(theme: ColourTheme, anchors: SideAnchors, lines: Lines, asNote: Holds, reserved: readonly [clipped: string, proposed: string]): Found {
  const chroma = ACCENT_CHROMA_AT_FULL_STRENGTH * (theme.accentStrength / 100);
  const works = everyOne(lines.asWord, asNote);
  const staysClear = everyOne(clearOf(reserved), plainlyNot([reserved[1]]), hueKeptClearOf(reserved));
  return sought(theme.accentHue, chroma, anchors.accent, { works, staysClear }) ?? { colour: reach(shadeOf(chroma, theme.accentHue), anchors.accent.liked, anchors.towards, works), turnedBy: 0 };
}

function noteOf(theme: ColourTheme, anchors: SideAnchors, asNote: Holds, accent: string, proposed: string): Found {
  const staysClear = everyOne(clearOf([accent, proposed]), plainlyNot([accent, proposed]), hueKeptClearOf([proposed]));
  return (
    sought(theme.noteHue, anchors.noteChroma, anchors.note, { works: asNote, staysClear }) ?? {
      colour: reach(shadeOf(anchors.noteChroma, theme.noteHue), anchors.note.liked, anchors.towards, asNote),
      turnedBy: 0,
    }
  );
}

function tracksAndSoundsOf(anchors: SideAnchors, asMark: Holds) {
  const seen = (shade: Shade, from: number) => reach(shade, from, anchors.towards, asMark);
  const tracks = Object.fromEntries(TRACK_COLOURS.map((colour) => [colour, seen(shadeOf(anchors.trackChroma, TRACK_HUES[colour]), anchors.trackLightness[colour])])) as Record<TrackColour, string>;
  const ofTheirOwn: Record<SoundOfItsOwn, string> = {
    lime: seen(shadeOfAnchor(anchors.soundsOfTheirOwn.lime), anchors.soundsOfTheirOwn.lime[0]),
    sand: seen(shadeOfAnchor(anchors.soundsOfTheirOwn.sand), anchors.soundsOfTheirOwn.sand[0]),
  };
  return { tracks, sounds: SOUNDS.map((colour) => ({ ...tracks, ...ofTheirOwn })[colour]) };
}

export function coloursOf(theme: ColourTheme, side: Side): WorkedOut {
  const anchors = ANCHORS[side];
  const held = RATIOS_HELD[theme.contrast];
  const { towards } = anchors;
  const grounds = groundsOf(theme, anchors);
  const { tinted, neutral, bg, surface, raised, keyWhite, keyBlack, keyboardBlack, kitShell, panels, rows, onColour } = grounds;
  const lines = linesOn(grounds, held);
  const kept = keptColoursOf(anchors, grounds, lines);
  const asNote = playedOrChosen(grounds, lines);
  const accentFound = accentOf(theme, anchors, lines, asNote, [kept.clipped, kept.proposed]);
  const accent = accentFound.colour;
  const noteFound = noteOf(theme, anchors, asNote, accent, kept.proposed);
  const note = noteFound.colour;

  const litSwitches = panels.map((panel) => laidOver(accent, LIT_SWITCH_SHARE, panel));
  const text = reach(tinted(INK_SHARE_OF_TINT), anchors.text, towards, standsOff([...panels, ...rows, ...litSwitches, laidOver(kitShell, KICK_SHELL_SHARE, surface)], held.text));
  const muted = reach(tinted(QUIET_SHARE_OF_TINT), anchors.muted, towards, standsOff([...panels, ...litSwitches], held.quiet));
  const { tracks, sounds } = tracksAndSoundsOf(anchors, lines.asMark);

  const turned: Turned[] = [
    { what: "accent" as const, by: accentFound.turnedBy },
    { what: "note" as const, by: noteFound.turnedBy },
  ].filter((each) => each.by > 0);

  const tokens: ColourTokens = {
    "--bg": bg,
    "--surface": surface,
    "--surface-raised": raised,
    "--border": reach(neutral, anchors.border, towards, lines.asMark),
    "--divider": grounds.divider,
    "--text": text,
    "--text-muted": muted,
    "--switch-off-border": muted,
    "--accent": accent,
    "--accent-text": onColour,
    "--bus": kept.bus,
    "--grid-line": grounds.gridLine,
    "--grid-bar-line": reach(neutral, anchors.gridBar, towards, standsOff(rows, held.bar)),
    "--key-white": keyWhite,
    "--key-black": keyBlack,
    "--keyboard-white": reach(neutral, anchors.keyboardWhite, towards, everyOne(standsOff([keyboardBlack], VISIBLE), standsOff([surface], SET_APART_FROM_ITS_GROUND))),
    "--keyboard-black": keyboardBlack,
    "--note": note,
    "--note-selected": accent,
    "--note-proposed": kept.proposed,
    "--note-lyric": onColour,
    "--check-mark": kept.checkMark,
    "--card-accepted": kept.accepted,
    "--card-set-aside": kept.setAside,
    "--card-discarded": kept.discarded,
    "--playhead": kept.playhead,
    "--recording": kept.clipped,
    "--meter": kept.meter,
    "--meter-clipped": kept.clipped,
    "--scale-marker": kept.bus,
    ...(Object.fromEntries(SOUND_TOKENS.map((token, place) => [token, sounds[place]])) as Record<(typeof SOUND_TOKENS)[number], string>),
    ...(Object.fromEntries(TRACK_COLOURS.map((colour) => [trackToken(colour), tracks[colour]])) as Record<ReturnType<typeof trackToken>, string>),
    "--kit-skin": tinted(KIT_SKIN_SHARE_OF_TINT)(anchors.kitSkin),
    "--kit-shell": kitShell,
    "--note-ghost": seeThrough(note, GHOST_SHARE),
    "--cycle-region": seeThrough(accent, anchors.cycleShare),
    "--cycle-region-off": seeThrough(muted, anchors.cycleOffShare),
    "--cycle-bar-off": seeThrough(muted, anchors.cycleBarOffShare),
    "--scale-root-line": seeThrough(kept.bus, anchors.rootLineShare),
  };
  return { tokens, turned };
}
