import { laidOver, ratio, readColour, type ReadColour, type Rgb } from "./contrastMaths";
import { MAX_VELOCITY, MIN_VELOCITY } from "./pianoRoll/editing";
import { BEAT_LINE_ALPHA, proposedVelocityAlpha, velocityAlpha } from "./pianoRoll/rollPicture";
import { TRACK_COLOURS, colourToken } from "./trackColours";

export type ThemeColours = Readonly<Record<string, string>>;

export interface Paint {
  token: string;
  strength?: number;
}

export type Stack = readonly Paint[];

export interface ContrastRule {
  what: string;
  ink: Stack;
  otherInk?: Stack;
  grounds: readonly Stack[];
  atLeast: number;
}

export interface MeasuredContrast {
  what: string;
  on: string;
  ratio: number;
  atLeast: number;
}

export const WORDS_RATIO = 4.5;
export const SEEN_RATIO = 3;
export const BAR_LINE_FROM_ROW_RATIO = 2;
export const BAR_LINE_FROM_BEAT_LINE_RATIO = 1.4;
export const CYCLE_ON_FROM_OFF_RATIO = 2;

export const QUIETEST_NOTE_CHECKED = 80;
export const LYRIC_INKS_APART = WORDS_RATIO ** 2;
export const LIT_FILL = 0.22;
export const PROPOSAL_BAND = 0.3;
export const SILENCED_BY_SOLO_TINT = 0.12;
export const ON_BUT_OVERRULED_TINT = 0.22;
export const ON_FILL = "--text-muted";
export const ON_TEXT = "--bg";
export const GREYED_MENU_ITEM = 0.5;

function colourOf(colours: ThemeColours, { token, strength = 1 }: Paint): ReadColour {
  const value = colours[token];
  if (value === undefined) throw new Error(`The theme has no ${token}, which the contrast check reads.`);
  const colour = readColour(value);
  if (!colour) throw new Error(`${token} is "${value}", which the contrast check cannot read: give it as #rrggbb or rgb().`);
  return { rgb: colour.rgb, alpha: colour.alpha * strength };
}

const named = ({ token, strength }: Paint) => (strength === undefined ? token : `${token} at ${Math.round(strength * 100)}%`);

export const stackName = (stack: Stack) => stack.map(named).join(" under ");

function flattened(colours: ThemeColours, stack: Stack): Rgb {
  const [bottom, ...above] = stack.map((paint) => colourOf(colours, paint));
  if (!bottom || bottom.alpha < 1) throw new Error(`${stackName(stack) || "A rule with no colours"} has nothing solid at the bottom to measure against.`);
  return above.reduce(laidOver, bottom.rgb);
}

export const contrast = (a: string, b: string) => {
  const [first, second] = [a, b].map((value) => readColour(value));
  if (!first || !second || first.alpha < 1 || second.alpha < 1) throw new Error(`Contrast is measured between two solid colours, not "${a}" and "${b}".`);
  return ratio(first.rgb, second.rgb);
};

const solid = (token: string): Stack => [{ token }];
const each = (tokens: readonly string[]) => tokens.map(solid);
const under = (grounds: readonly Stack[], ...paints: Paint[]) => grounds.map((ground) => [...ground, ...paints]);
const at = (token: string, strength: number): Paint => ({ token, strength });

const PANELS = each(["--bg", "--surface", "--surface-raised"]);
const CARDS = each(["--surface-raised", "--surface"]);
const KEY_ROWS = each(["--key-white", "--key-black"]);
const CYCLE_VEILS: readonly Stack[] = [[], solid("--cycle-region"), solid("--cycle-region-off")];
const underEachCycleVeil = (grounds: readonly Stack[]) => grounds.flatMap((ground) => CYCLE_VEILS.map((veil) => [...ground, ...veil]));

export const ROWS = underEachCycleVeil(KEY_ROWS);
export const GAPS_BETWEEN_CLIPS = underEachCycleVeil(under(KEY_ROWS, { token: "--clip-gap" }));
export const ROWS_AND_GAPS = [...ROWS, ...GAPS_BETWEEN_CLIPS];
const PROPOSAL_BAR = under(each(["--surface-raised"]), at("--note-proposed", PROPOSAL_BAND));

const CHECKED_VELOCITIES = [QUIETEST_NOTE_CHECKED, MAX_VELOCITY];
const drawnAsANote = (token: string) => CHECKED_VELOCITIES.map((velocity) => at(token, velocityAlpha(velocity)));
const SUNG_VELOCITIES = [MIN_VELOCITY, QUIETEST_NOTE_CHECKED, MAX_VELOCITY];
const underASungNote = (token: string) => SUNG_VELOCITIES.flatMap((velocity) => under(ROWS, at(token, velocityAlpha(velocity))));
const underAProposedNote = SUNG_VELOCITIES.flatMap((velocity) => under(ROWS_AND_GAPS, at("--note-proposed", proposedVelocityAlpha(velocity))));

const words = (what: string, ink: Stack, grounds: readonly Stack[]): ContrastRule => ({ what, ink, grounds, atLeast: WORDS_RATIO });
const LYRIC_DARK = solid("--lyric-dark");
const LYRIC_LIGHT = solid("--lyric-light");
const aLyric = (what: string, grounds: readonly Stack[]): ContrastRule => ({ ...words(what, LYRIC_DARK, grounds), otherInk: LYRIC_LIGHT });
const seen = (what: string, token: string, grounds: readonly Stack[]): ContrastRule => ({ what, ink: solid(token), grounds, atLeast: SEEN_RATIO });
const noteSeen = (what: string, token: string): ContrastRule[] =>
  drawnAsANote(token).map((note, place) => ({ what: `${what} at velocity ${CHECKED_VELOCITIES[place]}`, ink: [note], grounds: ROWS, atLeast: SEEN_RATIO }));

const barSeen = (what: string, token: string): ContrastRule[] =>
  drawnAsANote(token).map((bar, place) => ({ what: `${what} at velocity ${CHECKED_VELOCITIES[place]}`, ink: [bar], grounds: each(["--surface"]), atLeast: SEEN_RATIO }));

export const CONTRAST_RULES: readonly ContrastRule[] = [
  words("text", solid("--text"), [...PANELS, ...ROWS]),
  words("quiet text", solid("--text-muted"), PANELS),
  words("words on the accent", solid("--accent-text"), each(["--accent"])),
  words("text on what you are working on", solid("--text"), under(PANELS, at("--accent", LIT_FILL))),
  words("quiet text on what you are working on", solid("--text-muted"), under(each(["--surface"]), at("--accent", LIT_FILL))),
  words("the letter of a switch silenced by another's solo", solid("--text"), under(PANELS, at(ON_FILL, SILENCED_BY_SOLO_TINT))),
  words("words on a switch that is on", solid(ON_TEXT), each([ON_FILL])),
  words("text on a switch that is on but overruled", solid("--text"), under(PANELS, at(ON_FILL, ON_BUT_OVERRULED_TINT))),
  words("text on the proposal bar", solid("--text"), PROPOSAL_BAR),
  words("the warning red as a word", solid("--meter-clipped"), each(["--bg", "--surface"])),
  words("a recommended answer's tag", solid("--accent-as-words"), each(["--surface-raised"])),
  aLyric("a lyric on a note, in the more readable of its two inks", underASungNote("--note")),
  aLyric("a lyric on a chosen note, in the more readable of its two inks", underASungNote("--note-selected")),
  { what: "a lyric's dark ink against its light one", ink: LYRIC_DARK, grounds: [LYRIC_LIGHT], atLeast: LYRIC_INKS_APART },
  aLyric("a lyric on a proposed note while the proposal is heard, in the more readable of its two inks", underAProposedNote),
  aLyric("a lyric on a proposed note while the original is heard, in the more readable of its two inks", ROWS_AND_GAPS),

  seen("a control's edge", "--border", PANELS),
  seen("an off switch's edge", "--switch-off-border", PANELS),
  seen("the accent", "--accent", PANELS),
  seen("a switch that is on, against its panel", ON_FILL, PANELS),
  seen("the cycle's bar when it is on, against the ruler under its tint", ON_FILL, [[{ token: "--surface" }, { token: "--cycle-region" }]]),
  { what: "the cycle's bar when it is on, against its bar when it is off", ink: solid(ON_FILL), grounds: [[{ token: "--surface" }, { token: "--cycle-region-off" }, { token: "--cycle-bar-off" }]], atLeast: CYCLE_ON_FROM_OFF_RATIO },
  seen("a bus's mark", "--bus", PANELS),
  seen("a meter", "--meter", CARDS),
  seen("a clipped meter", "--meter-clipped", CARDS),
  seen("the recording light", "--recording", CARDS),
  ...TRACK_COLOURS.map((colour) => seen(`the track colour ${colour}`, colourToken(colour), CARDS)),
  ...Array.from({ length: 10 }, (_, place) => seen(`taught sound ${place}'s colour`, `--sound-${place}`, each(["--surface"]))),
  seen("a waiting card's edge", "--note-proposed", CARDS),
  seen("an accepted card's edge", "--card-accepted", CARDS),
  seen("a set-aside card's edge", "--card-set-aside", CARDS),
  seen("a discarded card's edge", "--card-discarded", CARDS),
  seen("the keyboard's black keys", "--keyboard-black", each(["--keyboard-white"])),
  seen("the edges of the proposal bar's buttons", "--text", PROPOSAL_BAR),
  seen("the chosen Hear button's edge", "--note-proposed", PROPOSAL_BAR),
  { what: "a greyed-out menu item", ink: [at("--text", GREYED_MENU_ITEM)], grounds: each(["--surface-raised"]), atLeast: SEEN_RATIO },

  ...noteSeen("a note", "--note"),
  ...noteSeen("a chosen note", "--note-selected"),
  ...barSeen("a note's velocity bar", "--note"),
  ...barSeen("a chosen note's velocity bar", "--note-selected"),
  seen("a proposed note's edge", "--note-proposed", ROWS_AND_GAPS),
  seen("the ring on a note a proposal removes, on the row around the note", "--note-proposed", ROWS_AND_GAPS),
  seen("a check mark's ring", "--check-mark", ROWS),
  seen("a stress mark you made", "--accent", ROWS),
  seen("the playhead", "--playhead", [...ROWS_AND_GAPS, solid("--surface")]),

  { what: "a bar line", ink: solid("--grid-bar-line"), grounds: ROWS_AND_GAPS, atLeast: BAR_LINE_FROM_ROW_RATIO },
  { what: "a bar line beside a beat line", ink: solid("--grid-bar-line"), grounds: under(ROWS_AND_GAPS, at("--grid-bar-line", BEAT_LINE_ALPHA)), atLeast: BAR_LINE_FROM_BEAT_LINE_RATIO },
];

const tokensOf = (rule: ContrastRule) => [...rule.ink, ...(rule.otherInk ?? []), ...rule.grounds.flat()].map(({ token }) => token);

export const TOKENS_THE_CHECK_READS: readonly string[] = [...new Set(CONTRAST_RULES.flatMap(tokensOf))];

const inkOn = (colours: ThemeColours, ground: Stack, ink: Stack) => ratio(flattened(colours, [...ground, ...ink]), flattened(colours, ground));

const measured = (colours: ThemeColours, { what, ink, otherInk, grounds, atLeast }: ContrastRule): MeasuredContrast[] =>
  grounds.map((ground) => ({
    what,
    on: stackName(ground),
    ratio: Math.max(inkOn(colours, ground, ink), otherInk ? inkOn(colours, ground, otherInk) : 0),
    atLeast,
  }));

export const themeContrasts = (colours: ThemeColours, rules: readonly ContrastRule[] = CONTRAST_RULES): MeasuredContrast[] =>
  rules.flatMap((rule) => measured(colours, rule));

export const contrastFailures = (colours: ThemeColours, rules: readonly ContrastRule[] = CONTRAST_RULES): MeasuredContrast[] =>
  themeContrasts(colours, rules).filter(({ ratio: found, atLeast }) => !(found >= atLeast));
