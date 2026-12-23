import { TRACK_COLOURS, type TrackColour } from "../trackColours";
import { contrastRatio, hexToOklch, laidOver, oklabDistance, oklchToHex, screenParts } from "./colour";
import type { ColourTheme, Contrast } from "./colourTheme";
import {
  BAR_LINE_FROM_BEAT_LINE_RATIO,
  BAR_LINE_FROM_ROW_RATIO,
  GREYED_MENU_ITEM,
  LIT_FILL,
  PROPOSAL_BAND,
  QUIETEST_NOTE_CHECKED,
  SEEN_RATIO,
  SILENCED_BY_SOLO_TINT,
  WORDS_RATIO,
} from "../themeContrast";
import { MAX_VELOCITY } from "../pianoRoll/editing";
import { BEAT_LINE_ALPHA, proposedVelocityAlpha, velocityAlpha } from "../pianoRoll/rollPicture";
import { SOUND_TOKENS, trackToken, type ColourTokens, type Side } from "./tokens";
import { APART, BOLDLY_READABLE, EASILY_READABLE, huesApart, KEPT_CLEAR_DEGREES, KICK_SHELL_SHARE, leastApart, PLAINLY_APART, SET_APART_FROM_ITS_GROUND } from "./yardsticks";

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
  clipGap: { ink: string; share: number };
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
    clipGap: { ink: "#000000", share: 0.38 },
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
    clipGap: { ink: "#14161c", share: 0.14 },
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
  normal: { text: EASILY_READABLE, quiet: WORDS_RATIO, mark: SEEN_RATIO, bar: BAR_LINE_FROM_ROW_RATIO },
  bolder: { text: BOLDLY_READABLE, quiet: EASILY_READABLE, mark: WORDS_RATIO, bar: SEEN_RATIO },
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
const SETTLING_ROUNDS = 4;
const A_LITTLE_OVER = 1.02;
const NOTE_STRENGTHS = [velocityAlpha(QUIETEST_NOTE_CHECKED), velocityAlpha(MAX_VELOCITY)];
const PROPOSED_STRENGTHS = [proposedVelocityAlpha(QUIETEST_NOTE_CHECKED), proposedVelocityAlpha(MAX_VELOCITY)];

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

const reaches = (one: string, other: string, ratio: number) => contrastRatio(one, other) >= ratio * A_LITTLE_OVER;

const standsOff =
  (grounds: readonly string[], ratio: number): Holds =>
  (colour) =>
    grounds.every((ground) => reaches(colour, ground, ratio));

const drawn = (colour: string, strengths: readonly number[], grounds: readonly string[]) =>
  grounds.flatMap((ground) => strengths.map((strength) => ({ ground, fill: laidOver(colour, strength, ground) })));

const carries =
  (ink: string, grounds: readonly string[], strengths: readonly number[]): Holds =>
  (colour) =>
    drawn(colour, strengths, grounds).every(({ fill }) => reaches(ink, fill, WORDS_RATIO));

const drawnStandsOff =
  (grounds: readonly string[], strengths: readonly number[], ratio: number): Holds =>
  (colour) =>
    drawn(colour, strengths, grounds).every(({ ground, fill }) => reaches(fill, ground, ratio));

const standsOffItselfAt =
  (strength: number, grounds: readonly string[], ratio: number): Holds =>
  (colour) =>
    grounds.every((ground) => reaches(colour, laidOver(colour, strength, ground), ratio));

const seenAt =
  (strength: number, grounds: readonly string[], ratio: number): Holds =>
  (colour) =>
    grounds.every((ground) => reaches(laidOver(colour, strength, ground), ground, ratio));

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

interface Veils {
  accent: string;
  muted: string;
}

interface Rows {
  all: readonly string[];
  gaps: readonly string[];
}

function rowsUnder(anchors: SideAnchors, { rows }: Grounds, veils: Veils | null): Rows {
  const veiled = (row: string) => (veils === null ? [row] : [row, laidOver(veils.accent, anchors.cycleShare, row), laidOver(veils.muted, anchors.cycleOffShare, row)]);
  return { all: rows.flatMap(veiled), gaps: rows.map((row) => laidOver(anchors.clipGap.ink, anchors.clipGap.share, row)).flatMap(veiled) };
}

interface Lines {
  asMark: Holds;
  onCards: Holds;
  onTheGrid: Holds;
}

const linesOn = ({ panels, surface, raised }: Grounds, rows: Rows, held: RatiosHeld): Lines => ({
  asMark: standsOff(panels, held.mark),
  onCards: standsOff([raised, surface], held.mark),
  onTheGrid: standsOff(rows.all, held.mark),
});

function inkThatCarries(inks: readonly string[], fills: readonly string[]): string {
  const least = (ink: string) => Math.min(...fills.map((fill) => contrastRatio(ink, fill)));
  return inks.find((ink) => least(ink) >= WORDS_RATIO * A_LITTLE_OVER) ?? inks.reduce((best, ink) => (least(ink) > least(best) ? ink : best));
}

type KeptColours = Record<Kept | "discarded" | "proposedLyric", string>;

function keptColoursOf(anchors: SideAnchors, grounds: Grounds, rows: Rows, { asMark, onCards, onTheGrid }: Lines): KeptColours {
  const { towards, kept } = anchors;
  const { neutral, bg, surface, raised, onColour, tinted } = grounds;
  const inks = [onColour, tinted(INK_SHARE_OF_TINT)(anchors.text), "#000000", "#ffffff"];
  const proposedFills = (colour: string) => drawn(colour, PROPOSED_STRENGTHS, rows.all).map(({ fill }) => fill);
  const carriesALyric: Holds = (colour) => inks.some((ink) => proposedFills(colour).every((fill) => reaches(ink, fill, WORDS_RATIO)));
  const keptAt = (name: Kept, holds: Holds) => reach(shadeOfAnchor(kept[name]), kept[name][0], towards, holds);
  const keptApart = (name: Kept, colour: string, holds: Holds) => heldApart(colour, shadeOfAnchor(kept[name]), kept[name][0], holds);
  const proposed = keptAt("proposed", everyOne(onCards, onTheGrid, standsOffItselfAt(PROPOSAL_BAND, [raised], SEEN_RATIO), carriesALyric));
  const accepted = keptAt("accepted", onCards);
  const clipped = keptAt("clipped", everyOne(onCards, standsOff([bg, surface], WORDS_RATIO)));
  const setAside = keptApart("setAside", keptAt("setAside", onCards), everyOne(onCards, clearOf([proposed, accepted])));
  return {
    proposed,
    proposedLyric: inkThatCarries(inks, proposedFills(proposed)),
    accepted,
    clipped,
    setAside,
    bus: keptAt("bus", asMark),
    playhead: keptAt("playhead", everyOne(asMark, onTheGrid, standsOff(rows.gaps, SEEN_RATIO))),
    checkMark: keptAt("checkMark", everyOne(asMark, onTheGrid)),
    meter: keptApart("meter", keptAt("meter", asMark), everyOne(asMark, clearOf([clipped]), plainlyNot([clipped]))),
    discarded: heldApart(reach(neutral, anchors.discarded, towards, onCards), neutral, anchors.discarded, everyOne(onCards, clearOf([proposed, accepted, setAside]))),
  };
}

const playedOrChosen = ({ onColour }: Grounds, rows: Rows, solidRatio: number): Holds =>
  everyOne(standsOff(rows.all, solidRatio), drawnStandsOff(rows.all, NOTE_STRENGTHS, SEEN_RATIO), carries(onColour, rows.all, NOTE_STRENGTHS));

const stillHolds = (before: Found | null, { works, staysClear }: Asked): Found | null => (before !== null && works(before.colour) && staysClear(before.colour) ? before : null);

interface Wanted {
  hue: number;
  chroma: number;
  liked: LightnessRange;
  asked: readonly Asked[];
  before: Found | null;
}

function found({ hue, chroma, liked, asked, before }: Wanted, towards: 1 | -1): Found {
  const fromBefore = asked.reduce<Found | null>((got, each) => got ?? stillHolds(before, each), null);
  const searched = () => asked.reduce<Found | null>((got, each) => got ?? sought(hue, chroma, liked, each), null);
  return fromBefore ?? searched() ?? { colour: reach(shadeOf(chroma, hue), liked.liked, towards, asked[asked.length - 1].works), turnedBy: 0 };
}

function accentOf(theme: ColourTheme, anchors: SideAnchors, { panels }: Grounds, asNotes: readonly Holds[], held: RatiosHeld, reserved: readonly [clipped: string, proposed: string], before: Found | null): Found {
  const staysClear = everyOne(clearOf(reserved), plainlyNot([reserved[1]]), hueKeptClearOf(reserved));
  const asked = asNotes.map((asNote, place) => ({ works: everyOne(standsOff(panels, place === 0 ? held.mark : SEEN_RATIO), asNote), staysClear }));
  return found({ hue: theme.accentHue, chroma: ACCENT_CHROMA_AT_FULL_STRENGTH * (theme.accentStrength / 100), liked: anchors.accent, asked, before }, anchors.towards);
}

function noteOf(theme: ColourTheme, anchors: SideAnchors, asNotes: readonly Holds[], accent: string, proposed: string, before: Found | null): Found {
  const staysClear = everyOne(clearOf([accent, proposed]), plainlyNot([accent, proposed]), hueKeptClearOf([proposed]));
  const asked = asNotes.map((works) => ({ works, staysClear }));
  return found({ hue: theme.noteHue, chroma: anchors.noteChroma, liked: anchors.note, asked, before }, anchors.towards);
}

function movedUntil(colour: string, towards: 1 | -1, holds: Holds): string {
  const { l, c, h } = hexToOklch(colour);
  return holds(colour) ? colour : reach(shadeOf(c, h), l, towards, holds);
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

interface Made {
  kept: KeptColours;
  accent: Found;
  note: Found;
  muted: string;
}

function madeUnder(theme: ColourTheme, anchors: SideAnchors, held: RatiosHeld, grounds: Grounds, before: Made | null): Made {
  const veils = before && { accent: before.accent.colour, muted: before.muted };
  const rows = rowsUnder(anchors, grounds, veils);
  const lines = linesOn(grounds, rows, held);
  const kept = keptColoursOf(anchors, grounds, rows, lines);
  const asNotes = [...new Set([held.mark, SEEN_RATIO])].map((solidRatio) => playedOrChosen(grounds, rows, solidRatio));
  const accent = accentOf(theme, anchors, grounds, asNotes, held, [kept.clipped, kept.proposed], before?.accent ?? null);
  const note = noteOf(theme, anchors, asNotes, accent.colour, kept.proposed, before?.note ?? null);
  const litOnTheToolbar = laidOver(accent.colour, LIT_FILL, grounds.surface);
  const muted = reach(grounds.tinted(QUIET_SHARE_OF_TINT), anchors.muted, anchors.towards, standsOff([...grounds.panels, litOnTheToolbar], held.quiet));
  return { kept, accent, note, muted };
}

function settled(theme: ColourTheme, anchors: SideAnchors, held: RatiosHeld, grounds: Grounds): Made {
  const round = (made: Made, left: number): Made => {
    const next = madeUnder(theme, anchors, held, grounds, made);
    return left === 0 || (next.accent.colour === made.accent.colour && next.muted === made.muted) ? next : round(next, left - 1);
  };
  return round(madeUnder(theme, anchors, held, grounds, null), SETTLING_ROUNDS);
}

export function coloursOf(theme: ColourTheme, side: Side): WorkedOut {
  const anchors = ANCHORS[side];
  const held = RATIOS_HELD[theme.contrast];
  const { towards } = anchors;
  const grounds = groundsOf(theme, anchors);
  const { tinted, neutral, bg, surface, raised, keyWhite, keyBlack, keyboardBlack, kitShell, panels, onColour } = grounds;
  const made = settled(theme, anchors, held, grounds);
  const { kept, muted } = made;
  const accent = made.accent.colour;
  const note = made.note.colour;
  const rows = rowsUnder(anchors, grounds, { accent, muted });
  const lines = linesOn(grounds, rows, held);

  const tintedByTheAccent = [LIT_FILL, SILENCED_BY_SOLO_TINT].flatMap((share) => panels.map((panel) => laidOver(accent, share, panel)));
  const underWords = [...panels, ...rows.all, ...tintedByTheAccent, laidOver(kept.proposed, PROPOSAL_BAND, raised), laidOver(kitShell, KICK_SHELL_SHARE, surface)];
  const text = reach(tinted(INK_SHARE_OF_TINT), anchors.text, towards, everyOne(standsOff(underWords, held.text), seenAt(GREYED_MENU_ITEM, [raised], SEEN_RATIO)));
  const barLine = reach(neutral, anchors.gridBar, towards, everyOne(standsOff(rows.all, held.bar), standsOffItselfAt(BEAT_LINE_ALPHA, rows.all, BAR_LINE_FROM_BEAT_LINE_RATIO)));
  const { tracks, sounds } = tracksAndSoundsOf(anchors, lines.asMark);

  const turned: Turned[] = [
    { what: "accent" as const, by: made.accent.turnedBy },
    { what: "note" as const, by: made.note.turnedBy },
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
    "--accent-as-words": movedUntil(accent, towards, standsOff([raised], WORDS_RATIO)),
    "--bus": kept.bus,
    "--grid-line": grounds.gridLine,
    "--grid-bar-line": barLine,
    "--key-white": keyWhite,
    "--key-black": keyBlack,
    "--keyboard-white": reach(neutral, anchors.keyboardWhite, towards, everyOne(standsOff([keyboardBlack], SEEN_RATIO), standsOff([surface], SET_APART_FROM_ITS_GROUND))),
    "--keyboard-black": keyboardBlack,
    "--note": note,
    "--note-selected": accent,
    "--note-proposed": kept.proposed,
    "--note-lyric": onColour,
    "--note-proposed-lyric": kept.proposedLyric,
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
    "--clip-gap": seeThrough(anchors.clipGap.ink, anchors.clipGap.share),
  };
  return { tokens, turned };
}
