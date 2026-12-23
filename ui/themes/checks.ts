import { contrastRatio, laidOver, oklabDistance } from "./colour";
import { SOUND_TOKENS, TRACK_TOKENS, type SolidToken } from "./tokens";
import {
  APART,
  COUNTABLE,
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

export type Paint = SolidToken | { lay: Paint; at: number; over: Paint };

export type SolidColours = Record<SolidToken, string>;

export const painted = (colours: SolidColours, paint: Paint): string =>
  typeof paint === "string" ? colours[paint] : laidOver(painted(colours, paint.lay), paint.at, painted(colours, paint.over));

const paintName = (paint: Paint): string => (typeof paint === "string" ? paint : `${paintName(paint.lay)} at ${Math.round(paint.at * 100)}% over ${paintName(paint.over)}`);

export type Check =
  | { kind: "contrast"; mark: Paint; ground: Paint; least: number; why: string }
  | { kind: "quieter"; line: SolidToken; than: SolidToken; ground: SolidToken; under: number; why: string }
  | { kind: "apart" | "plainlyApart" | "hue"; one: SolidToken; other: SolidToken; least: number; why: string };

export interface Checked {
  check: Check;
  got: number;
  passes: boolean;
}

const PANELS: readonly SolidToken[] = ["--bg", "--surface", "--surface-raised"];
export const ROWS: readonly SolidToken[] = ["--key-white", "--key-black"];
export const WRITES_WORDS: readonly SolidToken[] = ["--accent", "--bus", "--recording", "--meter-clipped", "--note-proposed", "--card-accepted", "--card-set-aside", "--card-discarded"];

const drawnOnRows = (token: SolidToken, strength: number): Paint[] => ROWS.map((row) => ({ lay: token, at: strength, over: row }));
const drawnOnItsRow = (token: SolidToken, strength: number, why: string): Check[] =>
  ROWS.map((row): Check => ({ kind: "contrast", mark: { lay: token, at: strength, over: row }, ground: row, least: VISIBLE, why }));
const litSwitches: Paint[] = PANELS.map((panel) => ({ lay: "--accent", at: LIT_SWITCH_SHARE, over: panel }));
const kickFace: Paint = { lay: "--kit-shell", at: KICK_SHELL_SHARE, over: "--surface" };

const contrasts = (marks: readonly Paint[], grounds: readonly Paint[], least: number, why: string): Check[] =>
  marks.flatMap((mark) => grounds.map((ground): Check => ({ kind: "contrast", mark, ground, least, why })));

const pairs = (kind: "apart" | "plainlyApart" | "hue", least: number, each: readonly (readonly [SolidToken, SolidToken, string])[]): Check[] =>
  each.map(([one, other, why]): Check => ({ kind, one, other, least, why }));

export const CHECKS: readonly Check[] = [
  ...contrasts(["--text"], [...PANELS, ...ROWS], READABLE, "words can be read"),
  ...contrasts(["--text"], [...litSwitches, kickFace], READABLE, "words on a lit switch and on the kick drum can be read"),
  ...contrasts(["--text-muted"], [...PANELS, ...litSwitches], READABLE, "quiet words can be read, on a lit switch too"),
  ...contrasts(["--accent-text"], ["--accent"], READABLE, "words on the accent can be read"),
  ...contrasts(["--note-lyric"], ["--note", ...drawnOnRows("--note", NOTE_AS_DRAWN)], READABLE, "a lyric on a note can be read"),
  ...contrasts(["--note-lyric"], ["--note-selected", ...drawnOnRows("--note-selected", NOTE_AS_DRAWN)], READABLE, "a lyric on a chosen note can be read"),
  ...contrasts(["--note-lyric"], drawnOnRows("--note-proposed", PROPOSED_AS_DRAWN), READABLE, "a lyric on a proposed note being heard can be read"),
  ...contrasts(["--note-proposed"], ROWS, READABLE, "a proposed note's lyric, written in its green on the grid, can be read"),
  ...contrasts(WRITES_WORDS, PANELS, READABLE, "words written in a colour that carries a meaning can be read"),
  ...contrasts(["--border", "--switch-off-border"], PANELS, VISIBLE, "control edges can be seen"),
  ...contrasts(["--meter", "--playhead"], PANELS, VISIBLE, "meters and the song map's playhead can be seen"),
  ...contrasts(TRACK_TOKENS, PANELS, VISIBLE, "track colours can be seen"),
  ...contrasts(SOUND_TOKENS, ["--surface"], VISIBLE, "taught sounds' colours can be seen"),
  ...contrasts(["--note", "--note-selected", "--playhead", "--check-mark"], ROWS, VISIBLE, "notes, the playhead and check marks can be seen on the grid"),
  ...drawnOnItsRow("--note", NOTE_AS_DRAWN, "a note at a new note's loudness can be seen on its row"),
  ...drawnOnItsRow("--note-selected", NOTE_AS_DRAWN, "a chosen note at a new note's loudness can be seen on its row"),
  ...drawnOnItsRow("--note-proposed", PROPOSED_AS_DRAWN, "a proposed note at a new note's loudness can be seen on its row"),
  ...contrasts(["--check-mark"], ["--surface"], VISIBLE, "check marks can be seen"),
  ...contrasts(["--grid-bar-line"], ROWS, COUNTABLE, "bar lines can be counted"),
  ...contrasts(["--keyboard-black"], ["--keyboard-white"], VISIBLE, "black keys stand apart from white"),
  ...contrasts(["--keyboard-white"], ["--surface"], SET_APART_FROM_ITS_GROUND, "the keyboard's white keys are set apart from the gutter"),
  { kind: "quieter", line: "--divider", than: "--border", ground: "--surface", under: VISIBLE, why: "panel lines stay quieter than control edges" },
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

const BETWEEN: Record<"apart" | "plainlyApart" | "hue", (one: string, other: string) => number> = { apart: leastApart, plainlyApart: oklabDistance, hue: huesApart };

export function measured(colours: SolidColours, check: Check): Checked {
  if (check.kind === "contrast") {
    const got = contrastRatio(painted(colours, check.mark), painted(colours, check.ground));
    return { check, got, passes: got >= check.least };
  }
  if (check.kind === "quieter") {
    const got = contrastRatio(colours[check.line], colours[check.ground]);
    return { check, got, passes: got < check.under && got < contrastRatio(colours[check.than], colours[check.ground]) };
  }
  const got = BETWEEN[check.kind](colours[check.one], colours[check.other]);
  return { check, got, passes: got >= check.least };
}

export const checked = (colours: SolidColours): Checked[] => CHECKS.map((check) => measured(colours, check));

export const failing = (colours: SolidColours): Checked[] => checked(colours).filter((each) => !each.passes);

export function checkName(check: Check): string {
  if (check.kind === "contrast") return `${paintName(check.mark)} on ${paintName(check.ground)}`;
  if (check.kind === "quieter") return `${check.line} quieter than ${check.than} on ${check.ground}`;
  return `${check.one} ${check.kind} ${check.other}`;
}
