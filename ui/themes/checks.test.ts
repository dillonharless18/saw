import { describe, expect, it } from "vitest";

import { seededRandom } from "../testing/seededRandom";
import { rule, stylesheetTokens, tokensWritingWords } from "../testing/themeRules";
import { CHECKS, checked, checkName, failing, measured, painted, WRITES_WORDS, type Check, type Paint, type SolidColours } from "./checks";
import { colourThemeLine } from "./colourTheme";
import { coloursOf } from "./coloursOf";
import { GALLERY, galleryColourTheme } from "./gallery";
import { randomColourTheme } from "../testing/randomColourThemes";
import { SIDES, type SolidToken } from "./tokens";
import { KICK_SHELL_SHARE, LIT_SWITCH_SHARE, NOTE_AS_DRAWN, PROPOSED_AS_DRAWN } from "./yardsticks";

const RANDOM_THEMES = 300;
const numbered = GALLERY.flatMap((each) => (each.theme ? [[each.name, each.theme] as const] : []));
const bothSides = numbered.flatMap(([name, theme]) => SIDES.map((side) => [name, side, theme] as const));
const said = (colours: SolidColours) => failing(colours).map(({ check, got }) => `${checkName(check)}: ${got.toFixed(2)}`);
const graphite = () => ({ ...coloursOf(galleryColourTheme("Graphite")!.theme!, "dark").tokens });

describe("the checks every colour theme must pass", () => {
  it.each(bothSides)("%s, %s side: passes every one", (_, side, theme) => {
    expect(said(coloursOf(theme, side).tokens)).toEqual([]);
  });

  it(`${RANDOM_THEMES} random themes from one seed pass every one, on both sides; they reach every hue, every depth and both contrasts, and some had their accent or note colour turned`, () => {
    const random = seededRandom(50);
    const themes = Array.from({ length: RANDOM_THEMES }, () => randomColourTheme(random));
    const broken: string[] = [];
    const turned = new Set<string>();
    for (const theme of themes) {
      for (const side of SIDES) {
        const made = coloursOf(theme, side);
        broken.push(...said(made.tokens).map((each) => `${colourThemeLine(theme)} ${side}: ${each}`));
        made.turned.forEach((each) => turned.add(each.what));
      }
    }
    expect(broken).toEqual([]);
    expect(new Set(themes.map((theme) => Math.floor(theme.accentHue / 30))).size).toBe(12);
    expect(new Set(themes.map((theme) => Math.floor(theme.backgroundHue / 30))).size).toBe(12);
    expect(new Set(themes.map((theme) => Math.sign(Math.round(theme.depth / 40)))).size).toBe(3);
    expect(new Set(themes.map((theme) => theme.contrast)).size).toBe(2);
    expect([...turned].sort()).toEqual(["accent", "note"]);
  }, 120_000);
});

describe("what is checked", () => {
  const count = (kind: Check["kind"]) => CHECKS.filter((check) => check.kind === kind).length;

  it("is words at 4.5 to 1, things to see at 3 to 1, colours kept apart, and hues kept clear", () => {
    expect({ contrast: count("contrast"), quieter: count("quieter"), apart: count("apart"), plainlyApart: count("plainlyApart"), hue: count("hue") }).toEqual({
      contrast: 115,
      quieter: 1,
      apart: 11,
      plainlyApart: 4,
      hue: 3,
    });
  });

  it("gives every check its own name and a reason in plain words", () => {
    expect(new Set(CHECKS.map(checkName)).size).toBe(CHECKS.length);
    for (const check of CHECKS) expect(check.why, checkName(check)).not.toBe("");
  });

  it("holds every token the stylesheet writes words in to the line for words", () => {
    const notAMeaning = ["--text", "--text-muted", "--accent-text", "--bg", "--kit-ink", "--kit-brass-ink"];
    const meaning = tokensWritingWords().filter((token) => !notAMeaning.includes(token));
    expect(meaning.length).toBeGreaterThan(0);
    for (const token of meaning) expect(WRITES_WORDS, token).toContain(token);
  });

  it("measures a note as the piano roll draws one at a new note's loudness, and a lit switch and the kick drum as the stylesheet mixes them", () => {
    expect(NOTE_AS_DRAWN).toBeCloseTo(0.904, 3);
    expect(PROPOSED_AS_DRAWN).toBeCloseTo(0.726, 3);
    expect(stylesheetTokens.dark["--lit-fill"]).toBe(`color-mix(in srgb, var(--accent) ${LIT_SWITCH_SHARE * 100}%, transparent)`);
    expect(rule(".is-kick .kit-piece-face")).toContain(`color-mix(in srgb, var(--kit-shell) ${KICK_SHELL_SHARE * 100}%, var(--surface))`);
  });

  it("reads today's stylesheet too, both sides, and gives a number for every check", () => {
    for (const side of SIDES) {
      const results = checked(stylesheetTokens[side] as SolidColours);
      expect(results).toHaveLength(CHECKS.length);
      for (const { check, got } of results) expect(Number.isFinite(got), checkName(check)).toBe(true);
    }
  });
});

describe("a check broken on purpose", () => {
  const topToken = (paint: Paint): SolidToken => (typeof paint === "string" ? paint : topToken(paint.lay));

  function broken(colours: SolidColours, check: Check): SolidColours {
    if (check.kind === "contrast") return { ...colours, [topToken(check.mark)]: painted(colours, check.ground) };
    if (check.kind === "quieter") return { ...colours, [check.line]: colours["--text"] };
    return { ...colours, [check.one]: colours[check.other] };
  }

  it.each(CHECKS.map((check) => [checkName(check), check] as const))("fails: %s", (_, check) => {
    const colours = graphite();
    expect(measured(colours, check).passes).toBe(true);
    expect(measured(broken(colours, check), check).passes).toBe(false);
  });

  it("names what five colours changed by hand break", () => {
    const colours: SolidColours = { ...graphite(), "--text-muted": "#4a4d55", "--meter": "#ff5a4f", "--note-proposed": "#4bc5cc", "--accent": "#ff4d4d", "--border": "#2e3038" };
    const names = failing(colours).map(({ check }) => check.why);
    expect(names).toContain("quiet words can be read, on a lit switch too");
    expect(names).toContain("a clipped meter looks different from a healthy one");
    expect(names).toContain("Claude's proposed notes look different from yours");
    expect(names).toContain("the accent is not the warning red");
    expect(names).toContain("control edges can be seen");
    expect(failing(colours).length).toBeGreaterThan(10);
  });
});
