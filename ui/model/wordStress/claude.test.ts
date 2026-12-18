import { describe, expect, it } from "vitest";
import type { ModelRequest, ModelTurn } from "../provider";
import { turn } from "../../testing/scriptedProvider";
import { CLAUDE, claudeStresses, stressesAnswered, stressRequest, type AskClaude, type KeptStresses } from "./claude";
import { known, stressDigits, UNKNOWN } from "./port";

const keptIn = (start: Record<string, Record<string, string>> = {}) => {
  const store = { ...start };
  const kept: KeptStresses & { store: typeof store } = {
    store,
    read: async (language) => ({ ...store[language] }),
    keep: async (language, stresses) => {
      store[language] = { ...store[language], ...stresses };
    },
  };
  return kept;
};

const answering = (text: string) => {
  const asked: ModelRequest[] = [];
  const ask: AskClaude = async (request) => {
    asked.push(request);
    return turn(text);
  };
  return { asked, ask };
};

const userText = (request: ModelRequest) => {
  const first = request.messages[0];
  return first.role === "user" ? first.text : "";
};

describe("asking Claude for the stresses of words", () => {
  it("asks for only the words given, in one request with no tools", () => {
    const request = stressRequest(["gonna", "glimmerous"], "en");

    expect(request.tools).toEqual([]);
    expect(request.messages).toHaveLength(1);
    expect(userText(request)).toContain("English");
    expect(userText(request)).toContain('["gonna","glimmerous"]');
  });

  it("names the language Claude is asked about", () => {
    expect(userText(stressRequest(["vamo"], "es"))).toContain("Spanish");
  });

  it("reads each asked word's digits as its syllables' stresses", () => {
    const answers = stressesAnswered('Here: {"gonna": "10", "glimmerous": "100", "yeah": "1"}', ["gonna", "glimmerous", "yeah"]);

    expect(answers.get("gonna")).toEqual(known(CLAUDE, ["primary", "unstressed"]));
    expect(answers.get("glimmerous")).toEqual(known(CLAUDE, ["primary", "unstressed", "unstressed"]));
    expect(answers.get("yeah")).toEqual(known(CLAUDE, ["primary"]));
  });

  it("reads 2 as a secondary stress", () => {
    expect(stressesAnswered('{"kaleidoscope": "0102"}', ["kaleidoscope"]).get("kaleidoscope")).toEqual(
      known(CLAUDE, ["unstressed", "primary", "unstressed", "secondary"]),
    );
  });

  it("leaves unknown a word Claude can't tell, left out, or answered in anything but digits", () => {
    const answers = stressesAnswered('{"zzx": "?", "gonna": 10, "wanna": "1a", "kinda": ""}', ["zzx", "gonna", "wanna", "kinda", "missing"]);

    expect([...answers.values()]).toEqual([UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN, UNKNOWN]);
  });

  it("takes no word it didn't ask about", () => {
    expect([...stressesAnswered('{"gonna": "10", "other": "1"}', ["gonna"]).keys()]).toEqual(["gonna"]);
  });

  it("leaves every word unknown when the answer is not JSON", () => {
    expect(stressesAnswered("I think gonna is GON-na.", ["gonna"]).get("gonna")).toBe(UNKNOWN);
    expect(stressesAnswered('{"gonna": "10"', ["gonna"]).get("gonna")).toBe(UNKNOWN);
  });

  it("writes stresses back as the digits it reads", () => {
    expect(stressDigits(["unstressed", "primary", "secondary"])).toBe("012");
  });
});

describe("Claude as a source of word stresses", () => {
  it("asks once for all the words, keeps what Claude knew, and gives the rest as unknown", async () => {
    const { asked, ask } = answering('{"gonna": "10", "zzx": "?"}');
    const kept = keptIn();

    const answers = await claudeStresses(ask, kept).stressesOf(["gonna", "zzx", "gonna"], "en");

    expect(asked).toHaveLength(1);
    expect(answers.get("gonna")).toEqual(known(CLAUDE, ["primary", "unstressed"]));
    expect(answers.get("zzx")).toBe(UNKNOWN);
    expect(kept.store).toEqual({ en: { gonna: "10" } });
  });

  it("answers a word kept for the project without asking Claude again", async () => {
    const { asked, ask } = answering('{"wanna": "10"}');

    const answers = await claudeStresses(ask, keptIn({ en: { gonna: "10" } })).stressesOf(["gonna", "wanna"], "en");

    expect(asked).toHaveLength(1);
    expect(userText(asked[0])).toContain('["wanna"]');
    expect(answers.get("gonna")).toEqual(known(CLAUDE, ["primary", "unstressed"]));
    expect(answers.get("wanna")).toEqual(known(CLAUDE, ["primary", "unstressed"]));
  });

  it("asks nothing when every word is kept", async () => {
    const { asked, ask } = answering("{}");

    await claudeStresses(ask, keptIn({ en: { gonna: "10" } })).stressesOf(["gonna"], "en");

    expect(asked).toHaveLength(0);
  });

  it("keeps a word's answer for its own language only", async () => {
    const { asked, ask } = answering('{"gonna": "10"}');

    await claudeStresses(ask, keptIn({ es: { gonna: "01" } })).stressesOf(["gonna"], "en");

    expect(asked).toHaveLength(1);
  });

  it("leaves the words unknown when Claude isn't set up", async () => {
    const kept = keptIn();

    const answers = await claudeStresses(async () => null, kept).stressesOf(["gonna"], "en");

    expect(answers.get("gonna")).toBe(UNKNOWN);
    expect(kept.store).toEqual({});
  });

  it("leaves the words unknown when Claude can't be reached", async () => {
    const offline: AskClaude = async () => {
      throw new Error("Could not reach Anthropic.");
    };

    expect((await claudeStresses(offline, keptIn()).stressesOf(["gonna"], "en")).get("gonna")).toBe(UNKNOWN);
  });

  it("takes nothing from an answer that did not finish", async () => {
    const cut: AskClaude = async (): Promise<ModelTurn> => turn('{"gonna": "10"}', "truncated");

    expect((await claudeStresses(cut, keptIn()).stressesOf(["gonna"], "en")).get("gonna")).toBe(UNKNOWN);
  });

  it("still answers when the kept stresses can't be read or kept", async () => {
    const { ask } = answering('{"gonna": "10"}');
    const broken: KeptStresses = {
      read: async () => {
        throw new Error("no project");
      },
      keep: async () => {
        throw new Error("no project");
      },
    };

    expect((await claudeStresses(ask, broken).stressesOf(["gonna"], "en")).get("gonna")).toEqual(known(CLAUDE, ["primary", "unstressed"]));
  });

  it("leaves a kept entry that isn't digits unknown and asks Claude for it", async () => {
    const { asked, ask } = answering('{"gonna": "10"}');

    await claudeStresses(ask, keptIn({ en: { gonna: "x" } })).stressesOf(["gonna"], "en");

    expect(asked).toHaveLength(1);
  });
});
