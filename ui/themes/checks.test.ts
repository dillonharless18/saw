import { describe, expect, it } from "vitest";

import { randomColourTheme } from "../testing/randomColourThemes";
import { seededRandom } from "../testing/seededRandom";
import { rule, stylesheetColours } from "../testing/themeRules";
import { CONTRAST_RULES, contrastFailures, TOKENS_THE_CHECK_READS, type ContrastRule, type ThemeColours } from "../themeContrast";
import { ALSO_HELD, apartHeld, apartName, CONTRAST_HELD, failing, KEPT_APART, KEPT_QUIETER, measured, quieterHeld, quieterName, type Between } from "./checks";
import { colourThemeLine } from "./colourTheme";
import { coloursOf } from "./coloursOf";
import { GALLERY, galleryColourTheme } from "./gallery";
import { COLOUR_TOKENS, SIDES } from "./tokens";
import { SECTION_KINDS } from "../sections/sectionPaints";
import { KICK_SHELL_SHARE } from "./yardsticks";

const RANDOM_COLOUR_THEMES = 300;
const numbered = GALLERY.flatMap((each) => (each.theme ? [[each.name, each.theme] as const] : []));
const bothSides = numbered.flatMap(([name, theme]) => SIDES.map((side) => [name, side, theme] as const));
const said = (colours: ThemeColours) => failing(colours).map(({ what, got }) => `${what}: ${got.toFixed(2)}`);
const graphite = (): ThemeColours => ({ ...coloursOf(galleryColourTheme("Graphite")!.theme!, "dark").tokens });
const tokensOf = ({ ink, otherInk = [], grounds }: ContrastRule) => [...new Set([...ink, ...otherInk, ...grounds.flat()].map(({ token }) => token))];

describe("the checks every colour theme must pass", () => {
  it.each(bothSides)("%s, %s side: passes every one, from its own colours alone", (_, side, theme) => {
    const { tokens } = coloursOf(theme, side);
    expect(said(tokens)).toEqual([]);
    expect(contrastFailures(tokens)).toEqual([]);
  });

  it(`${RANDOM_COLOUR_THEMES} random colour themes from one seed pass every one, on both sides; they reach every hue, every depth and both contrasts, and some had their accent or note colour turned`, () => {
    const random = seededRandom(50);
    const themes = Array.from({ length: RANDOM_COLOUR_THEMES }, () => randomColourTheme(random));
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
  }, 300_000);
});

describe("SAW's own colours, which the engine does not make (ADR 102)", () => {
  it.each(SIDES)("pass every check a colour theme is held to, on the %s side (bugs 554, 571, 456)", (side) => {
    expect(said(stylesheetColours(side))).toEqual([]);
  });
});

describe("what is checked", () => {
  const count = (kind: Between) => KEPT_APART.filter((check) => check.kind === kind).length;

  it("is every contrast rule SAW's own Dark and Light are held to, by the same measure", () => {
    expect(CONTRAST_HELD.slice(0, CONTRAST_RULES.length)).toEqual(CONTRAST_RULES);
    expect(CONTRAST_HELD).toHaveLength(CONTRAST_RULES.length + ALSO_HELD.length);
  });

  it("and a few more a colour theme could get wrong: words on the kick drum and words written in the bus colour, the recording red on the Talk button and in the toolbar, and the proposal green, and meters, the playhead, track colours, check marks, the keyboard and a section's name on its fill, on the grounds the first list leaves out", () => {
    expect(ALSO_HELD.map((each) => each.what)).toEqual([
      "text on the kick drum",
      "a bus's name in the mixer",
      "Listening on the Talk button",
      "Recording in the toolbar",
      "a proposed track's tag",
      "a meter on the page",
      "the playhead on the page",
      "the track colour --track-blue on the page",
      "the track colour --track-orange on the page",
      "the track colour --track-green on the page",
      "the track colour --track-yellow on the page",
      "the track colour --track-purple on the page",
      "the track colour --track-teal on the page",
      "the track colour --track-red on the page",
      "the track colour --track-pink on the page",
      "a check mark beside the grid",
      "the keyboard's white keys, set apart from the gutter",
      ...SECTION_KINDS.map((kind) => `a section's name on the fill of ${kind}`),
    ]);
    expect(rule(".is-kick .kit-piece-face")).toContain(`color-mix(in srgb, var(--kit-shell) ${KICK_SHELL_SHARE * 100}%, var(--surface))`);
  });

  it("and colours kept apart, as most eyes and as colour-blind eyes see them, with hues kept clear and panel lines kept quiet", () => {
    expect({ apart: count("apart"), plainlyApart: count("plainlyApart"), hue: count("hue"), quieter: KEPT_QUIETER.length }).toEqual({ apart: 11, plainlyApart: 4, hue: 3, quieter: 1 });
  });

  it("reads no colour but those a colour theme sets, so a colour theme can be checked before it reaches a page", () => {
    const read = [...TOKENS_THE_CHECK_READS, ...ALSO_HELD.flatMap(tokensOf), ...KEPT_APART.flatMap(({ one, other }) => [one, other]), ...KEPT_QUIETER.flatMap(({ line, than, ground }) => [line, than, ground])];
    for (const token of read) expect(COLOUR_TOKENS, token).toContain(token);
  });

  it("gives every check its own name, and the kept-apart ones a reason in plain words", () => {
    const names = measured(graphite()).map(({ what }) => what);
    expect(new Set(names).size).toBe(names.length);
    for (const check of [...KEPT_APART, ...KEPT_QUIETER]) expect(check.why).not.toBe("");
  });

  it("reads today's stylesheet too, both sides, and gives a number for every check", () => {
    for (const side of SIDES) for (const { what, got } of measured(stylesheetColours(side))) expect(Number.isFinite(got), what).toBe(true);
  });
});

describe("a check broken on purpose", () => {
  const ONE_GREY = "#777777";
  const allOneGrey = (colours: ThemeColours, rule: ContrastRule): ThemeColours => ({ ...colours, ...Object.fromEntries(tokensOf(rule).map((token) => [token, ONE_GREY])) });
  const fails = (colours: ThemeColours, rule: ContrastRule) => contrastFailures(colours, [rule]).length;

  it.each(CONTRAST_HELD.map((each) => [each.what, each] as const))("fails: %s", (_, each) => {
    const colours = graphite();
    expect(fails(colours, each)).toBe(0);
    expect(fails(allOneGrey(colours, each), each)).toBe(each.grounds.length);
  });

  it.each(KEPT_APART.map((check) => [apartName(check), check] as const))("fails: %s", (_, check) => {
    const colours = graphite();
    expect(apartHeld(colours, check).passes).toBe(true);
    expect(apartHeld({ ...colours, [check.one]: colours[check.other] }, check).passes).toBe(false);
  });

  it.each(KEPT_QUIETER.map((check) => [quieterName(check), check] as const))("fails: %s", (_, check) => {
    const colours = graphite();
    expect(quieterHeld(colours, check).passes).toBe(true);
    expect(quieterHeld({ ...colours, [check.line]: colours["--text"] }, check).passes).toBe(false);
    expect(quieterHeld({ ...colours, [check.line]: colours[check.than] }, check).passes).toBe(false);
  });

  it("names what five colours changed by hand break", () => {
    const colours: ThemeColours = { ...graphite(), "--text-muted": "#4a4d55", "--meter": "#ff5a4f", "--note-proposed": "#4bc5cc", "--accent": "#ff4d4d", "--border": "#2e3038" };
    const names = failing(colours).map(({ what }) => what);
    expect(names).toContain("quiet text on --bg");
    expect(names).toContain("--meter apart --meter-clipped");
    expect(names).toContain("--note apart --note-proposed");
    expect(names).toContain("--accent hue --meter-clipped");
    expect(names).toContain("a control's edge on --surface-raised");
    expect(names.length).toBeGreaterThan(10);
  });
});
