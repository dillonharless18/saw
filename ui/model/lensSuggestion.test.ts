import { describe, expect, it } from "vitest";

import { turn } from "../testing/scriptedProvider";
import { aReading, drumsAt } from "../testing/toneFixture";
import { LENSES } from "./lenses";
import { CLAUDE_OFF, LENS_SYSTEM, lensFromClaude, lensSuggested, lensSuggestionRequest, suggestLens, ASKING_FOR_A_LENS, NO_LENS_ASKED } from "./lensSuggestion";
import type { ModelRequest } from "./provider";
import type { AskClaude } from "./wordStress/claude";

const reading = aReading({
  examples: 3,
  tempo: [{ bpm: 92, group: 0, fold: "asRead", examples: [0, 1, 2], drums: drumsAt(16, [0, 1, 2]) }],
  tempoSelected: 0,
  key: [{ root: 9, minor: true, examples: [0, 1, 2], strength: 2, relativeRoot: 0 }],
  keySelected: 0,
  swing: [{ step: "1/16", percent: 58, low: 56, high: 61, examples: [0, 1] }],
  swingSelected: 0,
});

const saved = [
  { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] },
  { name: "Gone", parts: ["polka.groove"] },
];

const userText = (request: ModelRequest): string => {
  const first = request.messages[0];
  return first.role === "user" ? first.text : "";
};

const answering = (text: string, stop: "end" | "truncated" = "end") => {
  const asked: ModelRequest[] = [];
  const ask: AskClaude = async (request) => {
    asked.push(request);
    return turn(text, stop);
  };
  return { asked, ask };
};

describe("the lens suggestion request", () => {
  it("is one message with its own short system text and no tools", () => {
    const request = lensSuggestionRequest(reading, []);

    expect(request.system).toBe(LENS_SYSTEM);
    expect(request.tools).toEqual([]);
    expect(request.messages).toHaveLength(1);
  });

  it("sends the measurements as numbers: tempo, key, swing, drums, loudness and brightness", () => {
    const text = userText(lensSuggestionRequest(reading, []));

    expect(text).toContain('<tone examples="3">');
    expect(text).toContain("Tempo: 92 bpm (examples 1, 2, 3).");
    expect(text).toContain("Key: A minor (examples 1, 2, 3).");
    expect(text).toContain("Swing: measured 16ths at 58 %");
    expect(text).toContain("Drums at 92 bpm");
    expect(text).toContain("Loudness: −9 LUFS integrated");
    expect(text).toContain("Brightness: centroid 1.9 kHz");
  });

  it("names every lens by its id, adding its name only where the id doesn't say it, and not the lens cards", () => {
    const text = userText(lensSuggestionRequest(reading, []));

    for (const lens of LENSES) expect(text.split("\n")).toContain(lens.name.toLowerCase() === lens.id ? lens.id : `${lens.id} (${lens.name})`);
    expect(text).toContain("\nrnb-gospel (R&B & Gospel)\n");
    expect(text).toContain("\njazz\n");
    expect(text).not.toContain(LENSES[0].card);
  });

  it("lists the user's saved lenses by name with their parts, leaving out any with no part left", () => {
    const text = userText(lensSuggestionRequest(reading, saved));

    expect(text).toContain('"Jazz-metal": jazz.harmony, metal.groove');
    expect(text).not.toContain("Gone");
    expect(userText(lensSuggestionRequest(reading, []))).not.toContain("saved lenses");
  });

  it("asks for a groove, naming the lenses that have a Groove & drums part", () => {
    const request = lensSuggestionRequest(reading, []);

    expect(request.system).toContain('"groove"');
    expect(userText(request)).toContain("Lenses with a Groove & drums part: jazz, rock, country, electronic, hip-hop, rnb-gospel, latin, metal, blues, house, dubstep, afrobeats, reggae, prog-metal.");
  });

  it("says when no swing was read", () => {
    expect(userText(lensSuggestionRequest(aReading({ examples: 1 }), []))).toContain("Swing: none read.");
  });

  it("stays small: about 300 tokens or fewer at 4 characters a token", () => {
    const request = lensSuggestionRequest(reading, saved);

    expect((request.system.length + userText(request).length) / 4).toBeLessThan(350);
  });
});

describe("reading Claude's lens suggestion", () => {
  it("takes the first lens as the suggestion, the next two beside it, and the why", () => {
    expect(lensSuggested('{"lenses": ["rnb-gospel", "hip-hop", "pop"], "why": "Swung 16ths at 92 bpm with a clap on 2 and 4."}', [])).toEqual({
      lens: "rnb-gospel",
      others: ["hip-hop", "pop"],
      why: "Swung 16ths at 92 bpm with a clap on 2 and 4.",
      groove: null,
    });
  });

  it("reads Claude's groove: a lens id and its reason in one short sentence", () => {
    const read = lensSuggested('{"lenses": ["pop"], "why": "", "groove": "hip-hop", "grooveWhy": "  92 bpm with the snare on 2 and 4.  "}', []);

    expect(read?.groove).toEqual({ lens: "hip-hop", why: "92 bpm with the snare on 2 and 4." });
    expect(lensSuggested('{"lenses": ["pop"], "why": "", "groove": "", "grooveWhy": ""}', [])?.groove).toBeNull();
    expect(lensSuggested('{"lenses": ["pop"], "why": "", "groove": 3}', [])?.groove).toBeNull();
  });

  it("offers a saved lens by its name, as saved, in any case", () => {
    const read = lensSuggested('{"lenses": ["jazz-METAL", "Gone", "jazz"], "why": "Swung but heavy."}', saved);

    expect(read).toMatchObject({ lens: "Jazz-metal", others: ["jazz"] });
    expect(lensSuggested('{"lenses": ["Jazz-metal"], "why": ""}', [])).toBeNull();
  });

  it("reads the object out of words around it", () => {
    expect(lensSuggested('Here you go: {"lenses": ["jazz"], "why": "Swing."} Enjoy.', [])?.lens).toBe("jazz");
  });

  it("drops lenses SAW doesn't have, repeats, and any past two others", () => {
    expect(lensSuggested('{"lenses": ["polka", "jazz", "jazz", "rock", "pop", "latin"], "why": ""}', [])).toEqual({ lens: "jazz", others: ["rock", "pop"], why: "", groove: null });
  });

  it("reads no suggestion when no lens named is one SAW has, or the reply is not that object", () => {
    expect(lensSuggested('{"lenses": ["polka"], "why": "Oom-pah."}', [])).toBeNull();
    expect(lensSuggested('{"lenses": [], "why": ""}', [])).toBeNull();
    expect(lensSuggested('{"lenses": "jazz"}', [])).toBeNull();
    expect(lensSuggested("I'd pick jazz.", [])).toBeNull();
    expect(lensSuggested('{"lenses": ["jazz"]', [])).toBeNull();
  });

  it("keeps the why to one short line", () => {
    const why = lensSuggested(`{"lenses": ["jazz"], "why": "  ${"Long. ".repeat(60)}  "}`, [])?.why ?? "";

    expect(why.length).toBeLessThanOrEqual(200);
    expect(why.startsWith("Long.")).toBe(true);
    expect(lensSuggested('{"lenses": ["jazz"], "why": 7}', [])?.why).toBe("");
  });
});

describe("asking Claude for a lens", () => {
  it("asks nothing with Claude off", async () => {
    expect(await suggestLens(null, reading, [])).toEqual(CLAUDE_OFF);
  });

  it("offers the saved lenses it was given", async () => {
    const { asked, ask } = answering('{"lenses": ["Jazz-metal"], "why": "Swung and heavy."}');

    expect(await suggestLens(ask, reading, saved)).toMatchObject({ state: "suggested", suggestion: { lens: "Jazz-metal" } });
    expect(userText(asked[0])).toContain("Jazz-metal");
  });

  it("asks once and gives Claude's suggestion", async () => {
    const { asked, ask } = answering('{"lenses": ["pop", "rock", "country"], "why": "Even 8ths, loud and bright."}');

    expect(await suggestLens(ask, reading, [])).toEqual({ state: "suggested", suggestion: { lens: "pop", others: ["rock", "country"], why: "Even 8ths, loud and bright.", groove: null } });
    expect(asked).toHaveLength(1);
  });

  it("says it failed when the request fails, is cut short, or can't be read", async () => {
    const failing: AskClaude = async () => {
      throw new Error("offline");
    };

    expect((await suggestLens(failing, reading, [])).state).toBe("failed");
    expect((await suggestLens(answering('{"lenses": ["pop"], "why": ""}', "truncated").ask, reading, [])).state).toBe("failed");
    expect((await suggestLens(answering("Pop, I think.").ask, reading, [])).state).toBe("failed");
    expect((await suggestLens(async () => null, reading, [])).state).toBe("failed");
  });
});

describe("the lens the row starts on", () => {
  it("is Claude's suggestion, ticked", () => {
    expect(lensFromClaude({ state: "suggested", suggestion: { lens: "jazz", others: [], why: "", groove: null } })).toEqual({ ticked: true, id: "jazz" });
  });

  it("is the project's lens kept, unticked, without a suggestion", () => {
    for (const asked of [NO_LENS_ASKED, CLAUDE_OFF, ASKING_FOR_A_LENS, { state: "failed" } as const]) expect(lensFromClaude(asked)).toEqual({ ticked: false, id: null });
  });
});
