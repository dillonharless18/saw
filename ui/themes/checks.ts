import { CONTRAST_RULES, contrast, SEEN_RATIO, themeContrasts, WORDS_RATIO, type ContrastRule, type ThemeColours } from "../themeContrast";
import { TRACK_TOKENS, type SolidToken } from "./tokens";
import { APART, huesApart, KEPT_CLEAR_DEGREES, KICK_SHELL_SHARE, leastApart, PLAINLY_APART, SET_APART_FROM_ITS_GROUND } from "./yardsticks";
import { oklabDistance } from "./colour";
import { SECTION_NAME_RULES } from "../sections/sectionPaints";

export type Between = "apart" | "plainlyApart" | "hue";

export interface KeptApart {
  kind: Between;
  one: SolidToken;
  other: SolidToken;
  least: number;
  why: string;
}

export interface Quieter {
  line: SolidToken;
  than: SolidToken;
  ground: SolidToken;
  under: number;
  why: string;
}

export interface Measured {
  what: string;
  got: number;
  least: number;
  passes: boolean;
}

const on = (token: SolidToken) => [{ token }];
const PANELS: readonly SolidToken[] = ["--bg", "--surface", "--surface-raised"];

export const ALSO_HELD: readonly ContrastRule[] = [
  { what: "text on the kick drum", ink: on("--text"), grounds: [[{ token: "--surface" }, { token: "--kit-shell", strength: KICK_SHELL_SHARE }]], atLeast: WORDS_RATIO },
  { what: "a bus's name in the mixer", ink: on("--bus"), grounds: PANELS.map(on), atLeast: WORDS_RATIO },
  { what: "Listening on the Talk button", ink: on("--recording"), grounds: [on("--surface-raised")], atLeast: WORDS_RATIO },
  { what: "Recording in the toolbar", ink: on("--recording"), grounds: [on("--surface")], atLeast: WORDS_RATIO },
  { what: "a proposed track's tag", ink: on("--note-proposed"), grounds: [on("--surface"), on("--surface-raised")], atLeast: WORDS_RATIO },
  { what: "a meter on the page", ink: on("--meter"), grounds: [on("--bg")], atLeast: SEEN_RATIO },
  { what: "the playhead on the page", ink: on("--playhead"), grounds: [on("--bg"), on("--surface-raised")], atLeast: SEEN_RATIO },
  ...TRACK_TOKENS.map((token): ContrastRule => ({ what: `the track colour ${token} on the page`, ink: on(token), grounds: [on("--bg")], atLeast: SEEN_RATIO })),
  { what: "a check mark beside the grid", ink: on("--check-mark"), grounds: [on("--surface")], atLeast: SEEN_RATIO },
  { what: "the keyboard's white keys, set apart from the gutter", ink: on("--keyboard-white"), grounds: [on("--surface")], atLeast: SET_APART_FROM_ITS_GROUND },
  ...SECTION_NAME_RULES,
];

export const CONTRAST_HELD: readonly ContrastRule[] = [...CONTRAST_RULES, ...ALSO_HELD];

const pairs = (kind: Between, least: number, each: readonly (readonly [SolidToken, SolidToken, string])[]): KeptApart[] => each.map(([one, other, why]) => ({ kind, one, other, least, why }));

export const KEPT_APART: readonly KeptApart[] = [
  ...pairs("apart", APART, [
    ["--note", "--note-selected", "a chosen note looks different from the others"],
    ["--note", "--note-proposed", "Claude's proposed notes look different from yours"],
    ["--note-selected", "--note-proposed", "a chosen note looks different from a proposed one"],
    ["--meter", "--meter-clipped", "a clipped meter looks different from a healthy one"],
    ["--accent", "--meter-clipped", "the accent is not mistaken for the warning red"],
    ["--note-proposed", "--card-accepted", "a waiting card looks different from an accepted one"],
    ["--note-proposed", "--card-set-aside", "a waiting card looks different from one set aside"],
    ["--note-proposed", "--card-discarded", "a waiting card looks different from a discarded one"],
    ["--card-accepted", "--card-set-aside", "an accepted card looks different from one set aside"],
    ["--card-accepted", "--card-discarded", "an accepted card looks different from a discarded one"],
    ["--card-set-aside", "--card-discarded", "a card set aside looks different from a discarded one"],
  ]),
  ...pairs("plainlyApart", PLAINLY_APART, [
    ["--note", "--note-selected", "a chosen note is plainly a different colour"],
    ["--note", "--note-proposed", "a proposed note is plainly a different colour from yours"],
    ["--note-selected", "--note-proposed", "a chosen note is plainly a different colour from a proposed one"],
    ["--meter", "--meter-clipped", "a clipped meter is plainly a different colour"],
  ]),
  ...pairs("hue", KEPT_CLEAR_DEGREES, [
    ["--accent", "--meter-clipped", "the accent is not the warning red"],
    ["--accent", "--note-proposed", "the accent is not the green of Claude's proposals"],
    ["--note", "--note-proposed", "your notes are not the green of Claude's proposals"],
  ]),
];

export const KEPT_QUIETER: readonly Quieter[] = [{ line: "--divider", than: "--border", ground: "--surface", under: SEEN_RATIO, why: "panel lines stay quieter than control edges" }];

const BETWEEN: Record<Between, (one: string, other: string) => number> = { apart: leastApart, plainlyApart: oklabDistance, hue: huesApart };

export const apartName = ({ one, kind, other }: KeptApart) => `${one} ${kind} ${other}`;
export const quieterName = ({ line, than, ground }: Quieter) => `${line} quieter than ${than} on ${ground}`;

export function apartHeld(colours: ThemeColours, check: KeptApart): Measured {
  const got = BETWEEN[check.kind](colours[check.one], colours[check.other]);
  return { what: apartName(check), got, least: check.least, passes: got >= check.least };
}

export function quieterHeld(colours: ThemeColours, check: Quieter): Measured {
  const got = contrast(colours[check.line], colours[check.ground]);
  return { what: quieterName(check), got, least: check.under, passes: got < check.under && got < contrast(colours[check.than], colours[check.ground]) };
}

const contrastMeasured = (colours: ThemeColours): Measured[] =>
  themeContrasts(colours, CONTRAST_HELD).map(({ what, on: ground, ratio, atLeast }) => ({ what: `${what} on ${ground}`, got: ratio, least: atLeast, passes: ratio >= atLeast }));

export const measured = (colours: ThemeColours): Measured[] => [
  ...contrastMeasured(colours),
  ...KEPT_APART.map((check) => apartHeld(colours, check)),
  ...KEPT_QUIETER.map((check) => quieterHeld(colours, check)),
];

export const failing = (colours: ThemeColours): Measured[] => measured(colours).filter((each) => !each.passes);
