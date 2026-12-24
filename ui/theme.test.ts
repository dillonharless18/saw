import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

import { allRules, declares, declaresWhen, rule, stylesheetColours, token, tokenBlocks } from "./testing/themeRules";
import { contrast, ON_FILL } from "./themeContrast";
import { TRACK_COLOURS, colourToken } from "./trackColours";

const theme = readFileSync(join(__dirname, "theme.css"), "utf8");
const { dark, light } = tokenBlocks;
const themes = [
  ["dark", dark],
  ["light", light],
] as const;
const defines = (block: string, token: string) => new RegExp(`\\s${token}:\\s*[^;]+;`).test(block);

describe("the theme the page picks", () => {
  it("lights the page by its data-theme, so SAW's own choice wins over macOS's", () => {
    expect(light.startsWith(':root[data-theme="light"] {')).toBe(true);
    expect(theme).not.toContain("prefers-color-scheme");
  });

  it.each(themes)("draws the system's own controls in the %s theme's scheme", (name, block) => {
    expect(block).toMatch(new RegExp(`^[^}]*\\scolor-scheme: ${name};`));
  });
});

describe("the faint colours of a cycle that is off", () => {
  it.each(["--cycle-region-off", "--cycle-bar-off", "--outside-proposal"])("%s is defined in the dark theme and the light theme", (token) => {
    expect(defines(dark, token)).toBe(true);
    expect(defines(light, token)).toBe(true);
  });
});

const hexValue = (block: string, token: string) => {
  const found = new RegExp(`\\s${token}:\\s*(#[0-9a-f]{6});`, "i").exec(block);
  if (!found) throw new Error(`${token} is not a six-digit hex colour`);
  return found[1];
};

describe("bar lines you can count", () => {
  it.each(themes)("--grid-bar-line is 2:1 or more against both kinds of row in the %s theme", (_, block) => {
    const barLine = hexValue(block, "--grid-bar-line");
    expect(contrast(barLine, hexValue(block, "--key-white"))).toBeGreaterThanOrEqual(2);
    expect(contrast(barLine, hexValue(block, "--key-black"))).toBeGreaterThanOrEqual(2);
  });
});

describe("the piano roll's keyboard", () => {
  it.each(themes)("tells --keyboard-black from --keyboard-white at 3:1 or more in the %s theme", (_, block) => {
    expect(contrast(hexValue(block, "--keyboard-black"), hexValue(block, "--keyboard-white"))).toBeGreaterThanOrEqual(3);
  });

  it.each(themes)("names the row under the pointer in --text at 4.5:1 or more on both kinds of gutter row in the %s theme", (_, block) => {
    const text = hexValue(block, "--text");
    expect(contrast(text, hexValue(block, "--surface"))).toBeGreaterThanOrEqual(4.5);
    expect(contrast(text, hexValue(block, "--key-black"))).toBeGreaterThanOrEqual(4.5);
  });

  it.each(themes)("sets its white keys apart from the gutter's --surface in the %s theme", (_, block) => {
    expect(contrast(hexValue(block, "--keyboard-white"), hexValue(block, "--surface"))).toBeGreaterThanOrEqual(1.2);
  });
});

describe("control edges you can see", () => {
  const edges = ["--border", "--switch-off-border"];
  const grounds = ["--bg", "--surface", "--surface-raised"];
  const pairs = themes.flatMap(([name, block]) =>
    edges.flatMap((edge) => grounds.map((ground) => [edge, ground, name, block] as const)),
  );

  it.each(pairs)("%s is 3:1 or more against %s in the %s theme", (edge, ground, _, block) => {
    expect(contrast(hexValue(block, edge), hexValue(block, ground))).toBeGreaterThanOrEqual(3);
  });

  it.each(themes)("quiet panel lines keep their own, fainter --divider in the %s theme", (_, block) => {
    const surface = hexValue(block, "--surface");
    const divider = contrast(hexValue(block, "--divider"), surface);
    expect(divider).toBeLessThan(3);
    expect(divider).toBeLessThan(contrast(hexValue(block, "--border"), surface));
  });
});

describe("a plugin's open button", () => {
  it("is 24 px tall or more, in the full text colour", () => {
    expect(declares("button.track-plugin", "min-height", "24px")).toBe(true);
    expect(token("button.track-plugin", "color")).toBe("--text");
  });
});

describe("a track menu's note on an overruled switch", () => {
  it.each(themes)("reads at 4.5:1 or more against the menu's ground in the %s theme", (_, block) => {
    expect(token(".track-menu-note", "color")).toBe("--text-muted");
    expect(token(".clip-menu", "background")).toBe("--surface-raised");
    expect(contrast(hexValue(block, "--text-muted"), hexValue(block, "--surface-raised"))).toBeGreaterThanOrEqual(4.5);
  });
});

const trackColours = TRACK_COLOURS.map(colourToken);

describe("the track colours", () => {
  const drawnIn = [
    [".song-map-block", "border-color"],
    [".clip-block", "border"],
    [".song-map-name", "border-left"],
  ] as const;
  const onSurface = themes.flatMap(([name, block]) => trackColours.map((colour) => [colour, name, block] as const));

  it.each(onSurface)("%s stands out at 3:1 or more from the grounds it is drawn on in the %s theme", (colour, _, block) => {
    for (const ground of ["--surface", "--surface-raised"]) expect(contrast(hexValue(block, colour), hexValue(block, ground)), ground).toBeGreaterThanOrEqual(3);
  });

  it("are what a clip's edge, a song map row and a track head draw, and a Mix strip's bar unless it is not a track's", () => {
    for (const [selector, property] of drawnIn) expect(rule(selector)).toMatch(new RegExp(`\\s${property}:[^;]*var\\(--track-colour\\)`));
    expect(rule(".track-row")).toMatch(/\sbox-shadow:[^;]*var\(--track-colour\)/);
    for (const selector of [".clip-loop-handle", ".clip-repeats", ".clip-block.is-drawing", ".clip-block.is-proposed", ".clip-waveform"]) expect(rule(selector), selector).not.toMatch(/var\(--note\)/);
    expect(rule(".mix-strip-colour")).toMatch(/\sbackground: var\(--track-colour, var\(--border\)\);/);
  });
});

describe("the song map", () => {
  const ground = (block: string) => hexValue(block, token(".song-map", "background"));
  const lane = (block: string) => hexValue(block, token(".song-map-lane", "background"));
  const blockEdges = [...trackColours, token(".song-map-block.is-selected", "border-color"), "--recording"];
  const blocks = themes.flatMap(([name, block]) => blockEdges.map((edge) => [edge, name, block] as const));
  const marks = [token(".song-map-row.is-showing .song-map-lane", "outline-color")];
  const lit = themes.flatMap(([name, block]) => marks.map((mark) => [mark, name, block] as const));

  it.each(blocks)("edge a clip in %s at 3:1 or more against its lane and the map's ground in the %s theme", (edge, _, block) => {
    expect(contrast(hexValue(block, edge), lane(block))).toBeGreaterThanOrEqual(3);
    expect(contrast(hexValue(block, edge), ground(block))).toBeGreaterThanOrEqual(3);
  });

  it.each(lit)("draw %s at 3:1 or more against the map's ground in the %s theme", (mark, _, block) => {
    expect(contrast(hexValue(block, mark), ground(block))).toBeGreaterThanOrEqual(3);
  });

  it("marks a cycle that is on in the on fill, not the accent (bug 553)", () => {
    expect(declares(".song-map-cycle.is-on", "border-color", "var\\(--on-fill\\)")).toBe(true);
  });

  it.each(themes)("draw the on fill at 3:1 or more against the map's ground in the %s theme", (_, block) => {
    expect(contrast(hexValue(block, ON_FILL), ground(block))).toBeGreaterThanOrEqual(3);
  });

  it("draws the showing row's light clear of its lane, so a clip at either end of the song never touches it", () => {
    expect(declares(".song-map-row.is-showing .song-map-lane", "outline-offset", "1px")).toBe(true);
  });
});

describe("one select style", () => {
  const uiSources = readdirSync(__dirname, { recursive: true, encoding: "utf8" })
    .filter((path) => path.endsWith(".tsx") && !path.includes(".test."))
    .map((path) => readFileSync(join(__dirname, path), "utf8"));
  const selectClasses = uiSources.flatMap((source) =>
    [...source.matchAll(/<select\b[^>]*?className="([^"]+)"/g)].flatMap(([, names]) => names.split(" ").map((name) => `.${name}`)),
  );
  const looks = /\s(color|background[\w-]*|border[\w-]*|outline[\w-]*|appearance|-webkit-appearance|box-shadow):/;
  const namesASelect = (selector: string) => /(^|[\s>+~(])select\b/.test(selector) || selectClasses.some((name) => selector.includes(name));
  const theSelectRules = ["select", "select:hover", "select:focus-visible", "select:disabled"];

  it("draws every select from the theme, not the system", () => {
    expect(declares("select", "appearance", "none")).toBe(true);
    expect(declares("select", "color", "var\\(--text\\)")).toBe(true);
    expect(declares("select", "background-color", "var\\(--surface-raised\\)")).toBe(true);
    expect(declares("select", "border", "1px solid var\\(--border\\)")).toBe(true);
    expect(declares("select", "border-radius", "6px")).toBe(true);
    expect(/\sbackground-image:[^;]*var\(--text-muted\)/.test(rule("select"))).toBe(true);
  });

  it.each(themes)("draws its arrow in --text-muted at 3:1 or more against --surface-raised in the %s theme", (_, block) => {
    expect(contrast(hexValue(block, "--text-muted"), hexValue(block, "--surface-raised"))).toBeGreaterThanOrEqual(3);
  });

  it("answers the pointer as a button does", () => {
    expect(declares("select:hover", "border-color", "var\\(--text-muted\\)")).toBe(true);
    expect(declares("button:hover", "border-color", "var\\(--text-muted\\)")).toBe(true);
  });

  it("rings a focused select as a focused button is ringed", () => {
    expect(declares("select:focus-visible", "outline", "2px solid var\\(--accent\\)")).toBe(true);
    expect(declares("select:focus-visible", "outline-offset", "2px")).toBe(true);
  });

  it.each(themes.flatMap(([name, block]) => ["--bg", "--surface", "--surface-raised"].map((ground) => [ground, name, block] as const)))(
    "the focus ring is 3:1 or more against %s in the %s theme",
    (ground, _, block) => {
      expect(contrast(hexValue(block, "--accent"), hexValue(block, ground))).toBeGreaterThanOrEqual(3);
    },
  );

  it("finds the classes the UI gives its selects", () => {
    expect(selectClasses).toEqual(expect.arrayContaining([".track-sound", ".track-add", ".track-effects-menu"]));
  });

  it("leaves no select a look of its own", () => {
    const ownLooks = allRules()
      .filter(({ selectors }) => selectors.some(namesASelect) && !selectors.every((each) => theSelectRules.includes(each)))
      .filter(({ body }) => looks.test(body))
      .map(({ selectors }) => selectors.join(", "));
    expect(ownLooks).toEqual([]);
  });
});

describe("each track's level meter", () => {
  const fills = [token(".level-meter-fill", "background"), token(".level-meter.is-clipped .level-meter-fill", "background")];
  const pairs = themes.flatMap(([name, block]) => fills.map((fill) => [fill, name, block] as const));

  it("turns the warning colour when the track clipped, and lights the meter's end", () => {
    expect(fills).toEqual(["--meter", "--meter-clipped"]);
    expect(token(".level-meter.is-clipped::after", "background")).toBe("--meter-clipped");
  });

  it.each(themes)("defines --meter and --meter-clipped apart in the %s theme", (_, block) => {
    expect(hexValue(block, "--meter")).not.toBe(hexValue(block, "--meter-clipped"));
  });

  it.each(pairs)("fills in %s at 3:1 or more against the track list's --surface and the meter's own groove in the %s theme", (fill, _, block) => {
    expect(contrast(hexValue(block, fill), hexValue(block, "--surface"))).toBeGreaterThanOrEqual(3);
    expect(contrast(hexValue(block, fill), hexValue(block, token(".level-meter", "background")))).toBeGreaterThanOrEqual(3);
  });
});

describe("a proposal card's state", () => {
  const edge = (selector: string) => token(selector, "border-left-color");
  const states = [".proposal-card.is-open", ".proposal-card.is-accepted", ".proposal-card.is-setAside", ".proposal-card.is-discarded"];
  const pairs = themes.flatMap(([name, block]) => states.map((state) => [edge(state), name, block] as const));

  it("edges a card waiting for you in the green of proposed notes, and each decided state in a colour of its own", () => {
    expect(edge(".proposal-card.is-open")).toBe("--note-proposed");
    expect(new Set(states.map(edge)).size).toBe(states.length);
  });

  it("edges a brought-back or undone card in the discarded grey", () => {
    expect(edge(".proposal-card.is-broughtBack")).toBe(edge(".proposal-card.is-discarded"));
    expect(edge(".proposal-card.is-undone")).toBe(edge(".proposal-card.is-discarded"));
  });

  it.each(themes)("defines each state's colour apart in the %s theme", (_, block) => {
    const colours = states.map((state) => hexValue(block, edge(state)));
    expect(new Set(colours).size).toBe(states.length);
  });

  it.each(pairs)("draws its %s edge at 3:1 or more against the card's ground and the chat's --surface in the %s theme", (colour, _, block) => {
    expect(contrast(hexValue(block, colour), hexValue(block, token(".proposal-card", "background")))).toBeGreaterThanOrEqual(3);
    expect(contrast(hexValue(block, colour), hexValue(block, "--surface"))).toBeGreaterThanOrEqual(3);
  });

  it("moves the edge of a card Claude is still writing, and holds it still for reduced motion", () => {
    expect(rule(".proposal-card.is-writing::before")).toMatch(/\sanimation:\s*proposal-card-writing\s/);
    expect(declaresWhen("(prefers-reduced-motion: reduce)", ".proposal-card.is-writing::before", "animation", "none")).toBe(true);
  });

  it("names the outcome in normal-size text", () => {
    expect(rule(".proposal-fold")).not.toMatch(/font-size/);
    expect(token(".proposal-fold", "color")).toBe("--text");
  });
});

describe("the colours of taught sounds", () => {
  const sounds = Array.from({ length: 10 }, (_, place) => `--sound-${place}`);

  it.each(themes)("stand out from the teaching screen's ground in the %s theme", (_, block) => {
    for (const sound of sounds) expect(contrast(hexValue(block, sound), hexValue(block, "--surface")), sound).toBeGreaterThanOrEqual(3);
  });
});

describe("words at the strength of their colour", () => {
  const dimmed = /\sopacity:/;

  it("leaves the name of a switched-off effect in the quiet text colour, not dimmed again", () => {
    expect(token(".track-effect.is-off .track-effect-name", "color")).toBe("--text-muted");
    expect(rule(".track-effect.is-off .track-effect-name")).not.toMatch(dimmed);
  });

  it("gives a card's ✓ or ✕ the card's own text colour, which still reads when an earlier chat entry is dimmed", () => {
    const marks = allRules().filter(({ selectors }) => selectors.some((each) => each.includes(".proposal-mark")));
    expect(marks.filter(({ body }) => /\scolor:/.test(body))).toEqual([]);
    expect(token(".proposal-fold", "color")).toBe("--text");
  });

  it("writes every text box's hint in the quiet text colour at full strength", () => {
    expect(token("::placeholder", "color")).toBe("--text-muted");
    expect(declares("::placeholder", "opacity", "1")).toBe(true);
  });

  it("draws a question card's Other box as SAW's text boxes are drawn", () => {
    for (const [property, colour] of [["color", "--text"], ["background", "--bg"]] as const) {
      expect(token(".question-other input", property)).toBe(colour);
      expect(rule(".chat-form textarea,\n.chat-form input")).toContain(`${property}: var(${colour});`);
    }
    expect(declares(".question-other input", "border", "1px solid var\\(--border\\)")).toBe(true);
  });

  it("writes the letter of a switch silenced by another's solo in the text colour, inside a dashed edge of the on fill", () => {
    const silenced = '.track-switch.is-implied[aria-pressed="false"]';
    expect(token(silenced, "color")).toBe("--text");
    expect(token(silenced, "border-color")).toBe("--on-fill");
    expect(declares(silenced, "border-style", "dashed")).toBe(true);
  });

  it("writes the first-step hint in the text colour, since it lies on the rows and the cycle's tint", () => {
    expect(token(".first-step", "color")).toBe("--text");
  });

  it("dims a menu item that cannot be chosen once, not twice", () => {
    expect(declares('.clip-menu [role="menuitem"]:disabled', "opacity", "1")).toBe(true);
    expect(declares("button:disabled", "opacity", "0.5")).toBe(true);
  });
});

describe("edges on grounds where the usual edge colour is lost", () => {
  it("edges the proposal bar's buttons in the text colour, and the chosen Hear button in the proposal's green", () => {
    expect(token(".proposal-bar button", "border-color")).toBe("--text");
    expect(token(".proposal-hearing button.is-chosen", "border-color")).toBe("--note-proposed");
    expect(theme.indexOf("\n.proposal-bar button {")).toBeGreaterThan(theme.indexOf("\nbutton.primary {"));
    expect(theme.indexOf("\n.proposal-bar button {")).toBeGreaterThan(theme.indexOf("\nbutton:hover {"));
  });

  it("draws an automation lane's top edge as a control's edge", () => {
    expect(declares(".automation-lane", "border-top", "1px solid var\\(--border\\)")).toBe(true);
  });

  it("rings the loading bar's track in the edge colour without moving anything", () => {
    expect(declares(".opening-screen-card progress", "box-shadow", "0 0 0 1px var\\(--border\\)")).toBe(true);
    expect(declares(".opening-screen-card progress", "height", "6px")).toBe(true);
  });
});

describe("the accent as words", () => {
  it("is the accent itself in dark, where the accent can be read, and is what a recommended answer's tag wears", () => {
    const dark = stylesheetColours("dark");
    expect(dark["--accent-as-words"]).toBe(dark["--accent"]);
    expect(declares(".question-recommended", "color", "var\\(--accent-as-words\\)")).toBe(true);
  });
});

describe("a dragged note's ghost", () => {
  it("is the note's own colour, see-through, in both themes", () => {
    for (const [name] of themes) {
      const colours = stylesheetColours(name);
      const [, red, green, blue] = /^rgb\((\d+) (\d+) (\d+) \/ 0\.35\)$/.exec(colours["--note-ghost"]) ?? [];
      const asHex = `#${[red, green, blue].map((channel) => Number(channel).toString(16).padStart(2, "0")).join("")}`;
      expect(asHex, name).toBe(colours["--note"]);
    }
  });
});

describe("the Master row in Write", () => {
  const columnsOf = (selector: string) => /\sgrid-template-columns:\s*([^;]+);/.exec(rule(selector))?.[1];

  it("lays out on the track rows' columns, so its slider and dB line up with theirs", () => {
    expect(columnsOf(".bus-row")).toBe(columnsOf(".track-row"));
    expect(rule(".bus-row")).toMatch(/\scolumn-gap: 4px;/);
    expect(rule(".track-row")).toMatch(/\scolumn-gap: 4px;/);
  });
});
