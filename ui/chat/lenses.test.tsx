import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import type { NoteView, ProjectView } from "../bridge";
import { BLEND_LIMIT, LENS_SET_ASIDE, LENSES, lensBlock, lensOf, lensTokens, partPicked } from "../model/lenses";
import type { ModelRequest, ToolCall } from "../model/provider";
import { LENS_CHANGES_SYSTEM } from "../model/lensChanges";
import { lensFound, wordsSought } from "../model/lensSearch";
import { setLensTool } from "../model/lensTools";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { low, project, useFixedRollSize } from "../testing/rollFixture";
import { asks, callOn, createScriptedProvider, says, spends, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const jazz = lensOf("jazz")!;
const country = lensOf("country")!;

async function renderApp(start: ProjectView, scripts: Script[]) {
  const bridge = createFakeBridge(start);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const userText = (request: ModelRequest, which = -1): string => {
  const message = request.messages.filter((each) => each.role === "user").at(which);
  return message && "text" in message ? message.text : "";
};

async function firstRequestWith(lens: string | null): Promise<ModelRequest> {
  const { provider, user } = await renderApp({ ...project, lens }, [says("Here.")]);
  await askClaude(user, "what is here?", "Here.");
  cleanup();
  return provider.requests[0];
}

const toolResultsOf = (request: ModelRequest) => {
  const told = request.messages.at(-1);
  return told && "results" in told ? told.results : [];
};

const chat = () => within(screen.getByRole("complementary", { name: "Chat" }));

const strip = () => within(screen.getByRole("navigation", { name: "Panels" }));

const lensesPanel = () => within(screen.getByRole("region", { name: "Lenses" }));

const openLens = (user: ReturnType<typeof userEvent.setup>, name: string) => user.click(lensesPanel().getByRole("button", { name: `More about ${name}` }));

describe("a project's lens", () => {
  it("with none picked sends no lens text at all", async () => {
    const request = await firstRequestWith(null);

    expect(JSON.stringify(request.messages)).not.toMatch(/<lens|lens is now/);
    expect(userText(request)).toMatch(/^<project_context>\n[\s\S]*\n<\/project_context>\n\nwhat is here\?$/);
  });

  it("once picked adds only its card, after the cached part: the system prompt and tools are the same", async () => {
    const without = await firstRequestWith(null);
    const withJazz = await firstRequestWith("jazz");

    expect(withJazz.system).toBe(without.system);
    expect(withJazz.tools).toEqual(without.tools);
    expect(userText(withJazz)).toBe(userText(without).replace("\n\nwhat is here?", `\n\n${lensBlock(jazz)}\n\nwhat is here?`));
  });

  it("is picked from the Lenses panel, where every lens's card can be read", async () => {
    const { bridge, user } = await renderApp(project, []);

    await user.click(strip().getByRole("button", { name: "Lens" }));
    const lenses = screen.getByRole("region", { name: "Lenses" });
    await openLens(user, "Country");
    expect(within(lenses).getByLabelText("What the Country lens tells Claude").textContent).toContain(country.card);
    expect(within(lenses).getByText("In use:").textContent).toBe("In use: No lens");
    await user.click(within(lenses).getByRole("radio", { name: "Jazz" }));

    expect(bridge.lensCalls).toEqual(["jazz"]);
    expect(await strip().findByRole("button", { name: "Lens: Jazz" })).toBeTruthy();
    expect((within(lenses).getByRole("radio", { name: "Jazz" }) as HTMLInputElement).checked).toBe(true);
    await openLens(user, "Jazz");
    expect(within(lenses).getByText(new RegExp(`About ${lensTokens(jazz)} tokens, sent once`))).toBeTruthy();
  });

  it("can be set by Claude, which gets the card at once, and the chat says it was set", async () => {
    const setCountry: ToolCall = { id: "l1", name: "set_lens", input: { lens: "country" } };
    const { bridge, provider, user } = await renderApp(project, [asks(setCountry), says("I set the lens to Country."), says("Sure.")]);

    await askClaude(user, "it's a country song", "I set the lens to Country.");

    expect(bridge.lensCalls).toEqual(["country"]);
    expect(toolResultsOf(provider.requests[1])[0]?.content).toContain(lensBlock(country));
    expect(chat().getByText("Set the project's lens to Country")).toBeTruthy();
    expect(strip().getByRole("button", { name: "Lens: Country" })).toBeTruthy();

    await askClaude(user, "and the chorus?", "Sure.");

    expect(JSON.stringify(provider.requests[2].messages).split("Tools this lens leans on").length).toBe(2);
    expect(userText(provider.requests[2])).not.toContain("<lens");
  });

  it.each([
    { id: "hip-hop", asked: "a trap beat please" },
    { id: "rnb-gospel", asked: "a neo-soul progression please" },
    { id: "latin", asked: "a reggaeton beat please" },
    { id: "metal", asked: "a thrash riff please" },
    { id: "blues", asked: "a slow shuffle in A please" },
    { id: "house", asked: "a deep house groove please" },
    { id: "dubstep", asked: "a dubstep drop please" },
    { id: "afrobeats", asked: "an amapiano groove please" },
    { id: "reggae", asked: "a one drop riddim please" },
    { id: "scoring", asked: "a tense cue for a chase scene please" },
    { id: "prog-metal", asked: "a riff in 7/8 over a 4/4 beat please" },
  ])("is set to $id by Claude, which gets its card, also readable in the Lenses panel", async ({ id, asked }) => {
    const lens = lensOf(id)!;
    const setLens: ToolCall = { id: "l1", name: "set_lens", input: { lens: id } };
    const { bridge, provider, user } = await renderApp(project, [asks(setLens), says(`I set the lens to ${lens.name}.`)]);

    await askClaude(user, asked, `I set the lens to ${lens.name}.`);

    expect(bridge.lensCalls).toEqual([id]);
    expect(toolResultsOf(provider.requests[1])[0]?.content).toContain(lensBlock(lens));
    await user.click(strip().getByRole("button", { name: `Lens: ${lens.name}` }));
    const lenses = screen.getByRole("region", { name: "Lenses" });
    await openLens(user, lens.name);
    expect(within(lenses).getByLabelText(`What the ${lens.name} lens tells Claude`).textContent).toContain(lens.card);
    expect((within(lenses).getByRole("radio", { name: lens.name }) as HTMLInputElement).checked).toBe(true);
  });

  it("sends the card once, and says once that it was taken away when the user picks no lens", async () => {
    const { user, provider } = await renderApp({ ...project, lens: "jazz" }, [says("One."), says("Two."), says("Three.")]);

    await askClaude(user, "first", "One.");
    await askClaude(user, "second", "Two.");
    await user.click(strip().getByRole("button", { name: "Lens: Jazz" }));
    await user.click(lensesPanel().getByRole("button", { name: "Use no lens" }));
    await user.click(await strip().findByRole("button", { name: "Lens" }));
    await askClaude(user, "third", "Three.");

    expect(userText(provider.requests[0])).toContain(lensBlock(jazz));
    expect(userText(provider.requests[1])).not.toContain("<lens");
    expect(userText(provider.requests[2])).toContain(LENS_SET_ASIDE);
  });

  it("is taken away by Claude with none, and an unknown lens is refused", async () => {
    const takeAway: ToolCall = { id: "l1", name: "set_lens", input: { lens: "none" } };
    const unknown: ToolCall = { id: "l2", name: "set_lens", input: { lens: "polka" } };
    const { bridge, provider, user } = await renderApp({ ...project, lens: "rock" }, [asks(unknown, takeAway), says("Done.")]);

    await askClaude(user, "no lens please", "Done.");

    expect(bridge.lensCalls).toEqual([null]);
    const results = toolResultsOf(provider.requests[1]);
    expect(results[0]).toMatchObject({ isError: true });
    expect(String(results[0].content)).toContain("lens must be one of");
    expect(results[1].content).toBe(LENS_SET_ASIDE);
    expect(chat().getByText("Removed the project's lens")).toBeTruthy();
  });

  it("shows on the cost line what it adds to each message", async () => {
    const { user } = await renderApp({ ...project, lens: "jazz" }, [spends([callOn({ input: 900, output: 20 })], "Here.")]);

    await askClaude(user, "what is here?", "Here.");

    expect(chat().getByLabelText("What this chat cost").textContent).toContain(`Jazz lens: about ${lensTokens(jazz)} tokens, sent when picked`);
  });

  describe("as a blend", () => {
    const jazzMetal = { name: "Jazz harmony, Metal groove & drums, Jazz bass", parts: ["jazz.harmony", "metal.groove", "jazz.bass"] };

    it("is set by Claude from parts of lenses; Claude gets the blend's block and the clash, and the chat names the parts", async () => {
      const blend: ToolCall = { id: "l1", name: "set_lens", input: { lens: "blend", parts: ["jazz.bass", "metal.groove", "rock.harmony", "jazz.harmony"] } };
      const { bridge, provider, user } = await renderApp(project, [asks(blend), says("I blended them.")]);

      await askClaude(user, "jazz chords over a metal groove", "I blended them.");

      expect(bridge.lensCalls).toEqual([jazzMetal]);
      const told = String(toolResultsOf(provider.requests[1])[0]?.content);
      expect(told).toContain(`The project's lens is now a blend: ${jazzMetal.name}:\n${lensBlock(lensOf(jazzMetal)!)}`);
      expect(told).toContain("jazz.harmony replaced rock.harmony: a blend has one part of each kind.");
      expect(told).toContain("Jazz bass assumes a swung feel; Metal groove & drums is straight: follow the groove.");
      expect(chat().getByText(`Set the project's lens to a blend: Jazz harmony, Metal groove & drums, Jazz bass`)).toBeTruthy();
    });

    it("is kept by the project, sent once with the next message and shown, checked, in the Lenses panel", async () => {
      const { provider, user } = await renderApp({ ...project, lens: jazzMetal }, [says("One."), says("Two.")]);

      await askClaude(user, "first", "One.");
      await askClaude(user, "second", "Two.");

      expect(userText(provider.requests[0])).toContain(lensBlock(lensOf(jazzMetal)!));
      expect(userText(provider.requests[1])).not.toContain("<lens");
      await user.click(strip().getByRole("button", { name: `Lens: ${jazzMetal.name}` }));
      const lenses = screen.getByRole("region", { name: "Lenses" });
      expect((within(lenses).getByRole("radio", { name: `Blend: ${jazzMetal.name}` }) as HTMLInputElement).checked).toBe(true);
      await openLens(user, `Blend: ${jazzMetal.name}`);
      expect(within(lenses).getByLabelText("What the blend tells Claude").textContent).toBe(lensOf(jazzMetal)!.card);
    });

    it("is built by hand in the Lenses panel, a row per kind, with the clash and cost shown before it is used; Claude gets it next message", async () => {
      const { bridge, provider, user } = await renderApp(project, [says("Here.")]);

      await user.click(strip().getByRole("button", { name: "Lens" }));
      await user.click(screen.getByRole("button", { name: "Blend…" }));
      const grid = within(screen.getByRole("region", { name: "Blend" }));
      const use = grid.getByRole("button", { name: "Use in this project" }) as HTMLButtonElement;
      expect(use.disabled).toBe(true);
      await user.selectOptions(grid.getByRole("combobox", { name: "Harmony" }), "Jazz");
      await user.selectOptions(grid.getByRole("combobox", { name: "Groove & drums" }), "Metal");
      expect(grid.getByText("These parts don't disagree on feel or tempo.")).toBeTruthy();
      await user.selectOptions(grid.getByRole("combobox", { name: "Bass" }), "Jazz");

      expect(grid.getByLabelText("Bass, from Jazz").textContent).toBe(partPicked("jazz.bass")!.part.text);
      expect(grid.getByRole("list", { name: "Where the parts disagree" }).textContent).toContain(
        "Jazz bass assumes a swung feel; Metal groove & drums is straight. Claude will follow the groove.",
      );
      expect(grid.getByLabelText("What the blend costs").textContent).toBe(`About ${lensTokens(lensOf(jazzMetal)!)} tokens of ${BLEND_LIMIT}.`);
      await user.click(use);

      expect(bridge.lensCalls).toEqual([jazzMetal]);
      expect(((await screen.findByRole("radio", { name: `Blend: ${jazzMetal.name}` })) as HTMLInputElement).checked).toBe(true);
      await user.click(screen.getByRole("button", { name: "Back to chat" }));
      await askClaude(user, "what is here?", "Here.");
      expect(userText(provider.requests[0])).toContain(lensBlock(lensOf(jazzMetal)!));
    });

    it("lists in each row only the lenses with that kind, and choosing — clears a row", async () => {
      const { user } = await renderApp({ ...project, lens: jazzMetal }, []);

      await user.click(strip().getByRole("button", { name: `Lens: ${jazzMetal.name}` }));
      await user.click(screen.getByRole("button", { name: "Blend…" }));
      const grid = within(screen.getByRole("region", { name: "Blend" }));
      const bass = grid.getByRole("combobox", { name: "Bass" }) as HTMLSelectElement;
      expect(bass.value).toBe("jazz");
      const offered = within(bass).getAllByRole("option").map((option) => option.textContent);
      expect(offered[0]).toBe("—");
      expect(offered).not.toContain("Metal");
      expect(offered.slice(1)).toEqual(LENSES.filter((lens) => lens.parts.some((part) => part.kind === "bass")).map(({ name }) => name));

      await user.selectOptions(bass, "—");

      expect(bass.value).toBe("");
      expect(grid.queryByLabelText("Bass, from Jazz")).toBeNull();
      expect(grid.queryByRole("list", { name: "Where the parts disagree" })).toBeNull();
    });

    it("starts from a built-in lens's parts, read under that lens", async () => {
      const metal = lensOf("metal")!;
      const { user } = await renderApp(project, []);

      await user.click(strip().getByRole("button", { name: "Lens" }));
      await openLens(user, "Metal");
      const parts = screen.getByRole("list", { name: "What Metal will change" });
      expect(parts.textContent).toContain(`Groove & drums: ${metal.parts[1].plain}`);
      expect(lensesPanel().getByLabelText("What the Metal lens tells Claude").textContent).toContain(metal.parts[1].text);
      await user.click(screen.getByRole("button", { name: "Start a blend from Metal" }));

      const grid = within(screen.getByRole("region", { name: "Blend" }));
      expect((grid.getByRole("combobox", { name: "Harmony" }) as HTMLSelectElement).value).toBe("metal");
      expect((grid.getByRole("combobox", { name: "Groove & drums" }) as HTMLSelectElement).value).toBe("metal");
      expect((grid.getByRole("combobox", { name: "Sound & mix" }) as HTMLSelectElement).value).toBe("metal");
      expect((grid.getByRole("combobox", { name: "Melody" }) as HTMLSelectElement).value).toBe("");
    });

    it("over the limit can't be used, and the cost line names the part to drop", async () => {
      const { user } = await renderApp(project, []);

      await user.click(strip().getByRole("button", { name: "Lens" }));
      await user.click(screen.getByRole("button", { name: "Blend…" }));
      const grid = within(screen.getByRole("region", { name: "Blend" }));
      await user.selectOptions(grid.getByRole("combobox", { name: "Harmony" }), "rnb-gospel");
      await user.selectOptions(grid.getByRole("combobox", { name: "Groove & drums" }), "Latin");
      await user.selectOptions(grid.getByRole("combobox", { name: "Bass" }), "Hip-hop");
      await user.selectOptions(grid.getByRole("combobox", { name: "Melody" }), "Pop");

      expect(grid.getByLabelText("What the blend costs").textContent).toMatch(new RegExp(`tokens of ${BLEND_LIMIT}\\. Too many: drop Hip-hop bass to fit\\.$`));
      expect((grid.getByRole("button", { name: "Use in this project" }) as HTMLButtonElement).disabled).toBe(true);
    });

    it("refuses a part a lens doesn't have, naming that lens's parts, and a blend over its limit, naming the part to drop", async () => {
      const unknown: ToolCall = { id: "l1", name: "set_lens", input: { lens: "blend", parts: ["jazz.harmony", "metal.bass"] } };
      const tooBig: ToolCall = { id: "l2", name: "set_lens", input: { lens: "blend", parts: ["rnb-gospel.harmony", "latin.groove", "hip-hop.bass", "pop.melody"] } };
      const partsAlone: ToolCall = { id: "l3", name: "set_lens", input: { lens: "jazz", parts: ["jazz.harmony"] } };
      const { bridge, provider, user } = await renderApp(project, [asks(unknown, tooBig, partsAlone), says("Sorry.")]);

      await askClaude(user, "blend these", "Sorry.");

      expect(bridge.lensCalls).toEqual([]);
      const results = toolResultsOf(provider.requests[1]);
      expect(results.every((result) => result.isError)).toBe(true);
      expect(String(results[0].content)).toContain(`"metal.bass" is not a part: Metal's parts are metal.harmony, metal.groove, metal.sound.`);
      expect(String(results[1].content)).toMatch(new RegExp(`over the ${BLEND_LIMIT} a blend may have: drop hip-hop.bass and set it again`));
      expect(String(results[2].content)).toContain('parts are for a blend');
    });
  });

  it("costs what the plan measured with every request: blending adds about 135 tokens to set_lens", () => {
    const MEASURED_TOKENS = 387;
    const { spec } = setLensTool(createFakeBridge(project), () => {});
    expect(spec.strict).toBe(false);
    expect((spec.inputSchema as { required: string[] }).required).toEqual(["lens", "parts"]);
    expect(Math.ceil(JSON.stringify(spec).length / 4)).toBeLessThanOrEqual(MEASURED_TOKENS);
  });
});

describe("the Lens panel's list", () => {
  const isOpen = (name: string) => lensesPanel().getByRole("button", { name: `More about ${name}` }).getAttribute("aria-expanded") === "true";
  const builtInNames = () => within(lensesPanel().getByRole("list", { name: "Built in" })).getAllByRole("radio").map((radio) => radio.parentElement?.textContent?.trim());
  const search = () => lensesPanel().getByRole("searchbox", { name: "Find a lens" }) as HTMLInputElement;

  async function openPanel(start: ProjectView = project) {
    const opened = await renderApp(start, []);
    await opened.user.click(strip().getByRole("button", { name: /^Lens/ }));
    return opened;
  }

  it("opens a lens in place by its chevron, by click or keyboard, without picking it, one lens at a time", async () => {
    const { bridge, user } = await openPanel();

    expect(isOpen("Blues")).toBe(false);
    expect(lensesPanel().queryByRole("list", { name: "What Blues will change" })).toBeNull();
    await openLens(user, "Blues");
    expect(isOpen("Blues")).toBe(true);
    expect(lensesPanel().getByRole("list", { name: "What Blues will change" })).toBeTruthy();
    expect(lensesPanel().getByText("What Claude reads", { selector: "summary" })).toBeTruthy();

    lensesPanel().getByRole("button", { name: "More about Jazz" }).focus();
    await user.keyboard("{Enter}");
    expect(isOpen("Jazz")).toBe(true);
    expect(isOpen("Blues")).toBe(false);
    await user.keyboard("{Enter}");
    expect(isOpen("Jazz")).toBe(false);

    expect(bridge.lensCalls).toEqual([]);
    expect((lensesPanel().getByRole("radio", { name: "Blues" }) as HTMLInputElement).checked).toBe(false);
  });

  it("picks a lens on its folded line, opening nothing, names it at the top, and Use no lens takes it away", async () => {
    const { bridge, user } = await openPanel();

    await user.click(lensesPanel().getByRole("radio", { name: "Blues" }));

    expect(bridge.lensCalls).toEqual(["blues"]);
    expect(isOpen("Blues")).toBe(false);
    await waitFor(() => expect(lensesPanel().getByText("In use:").textContent).toBe("In use: Blues"));
    await user.click(lensesPanel().getByRole("button", { name: "Use no lens" }));
    expect(bridge.lensCalls).toEqual(["blues", null]);
    await waitFor(() => expect(lensesPanel().getByText("In use:").textContent).toBe("In use: No lens"));
    expect(lensesPanel().queryByRole("button", { name: "Use no lens" })).toBeNull();
  });

  it("finds lenses by name as you type, a line found by its name showing no part", async () => {
    const { user } = await openPanel();

    await user.type(search(), "blu");

    const found = LENSES.filter((lens) => lensFound(lens, wordsSought("blu")) !== null);
    expect(builtInNames()).toEqual(found.map(({ name }) => name));
    expect(lensesPanel().getByRole("heading", { name: `Built in (${found.length})` })).toBeTruthy();
    expect(lensesPanel().getByRole("radio", { name: "Blues" }).closest("li")!.querySelector(".lens-found")).toBeNull();
  });

  it("finds lenses by the words in their parts, showing on each line the part it was found in, and Escape clears the search first", async () => {
    const { user } = await openPanel();

    await user.type(search(), "triplet");

    expect(builtInNames()).toEqual(LENSES.filter((lens) => lensFound(lens, wordsSought("triplet")) !== null).map(({ name }) => name));
    const bluesLine = lensesPanel().getByRole("radio", { name: "Blues" }).closest("li")!;
    expect(bluesLine.textContent).toContain("Groove & drums: …8ths long-short, a triplet with its middle note left out");
    expect(within(bluesLine).getByText("triplet", { selector: "mark" })).toBeTruthy();

    await user.keyboard("{Escape}");

    expect(search().value).toBe("");
    expect(builtInNames()).toEqual(LENSES.map(({ name }) => name));
    expect(screen.getByRole("region", { name: "Lenses" })).toBeTruthy();
  });

  it("says when no lens has the words sought", async () => {
    const { user } = await openPanel();

    await user.type(search(), "polka");

    expect(lensesPanel().getByRole("status").textContent).toBe("No lens has “polka”.");
    expect(lensesPanel().queryAllByRole("radio")).toEqual([]);
  });

  it("keeps a lens hidden by the search the one in use", async () => {
    const { bridge, user } = await openPanel({ ...project, lens: "jazz" });

    await user.type(search(), "blues");

    expect(lensesPanel().queryByRole("radio", { name: "Jazz" })).toBeNull();
    expect(lensesPanel().getByText("In use:").textContent).toBe("In use: Jazz");
    await user.clear(search());
    expect((lensesPanel().getByRole("radio", { name: "Jazz" }) as HTMLInputElement).checked).toBe(true);
    expect(bridge.lensCalls).toEqual([]);
  });

  it("opens the blend grid where Blend… is, above the lenses, and brings it into view when a blend starts from a lens", async () => {
    const shown = vi.fn();
    Element.prototype.scrollIntoView = shown;
    const { user } = await openPanel();

    await openLens(user, "Blues");
    await user.click(lensesPanel().getByRole("button", { name: "Start a blend from Blues" }));

    const grid = lensesPanel().getByRole("region", { name: "Blend" });
    expect(shown.mock.contexts).toContain(grid);
    expect(grid.compareDocumentPosition(lensesPanel().getByRole("list", { name: "Built in" })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(search().compareDocumentPosition(grid) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    Reflect.deleteProperty(Element.prototype, "scrollIntoView");
  });
});

describe("what a lens will change", () => {
  const BEAT = project.ticksPerBeat;
  const swungEighths: NoteView[] = Array.from({ length: 8 }, (_, at) => [
    { ...low, noteId: 100 + 2 * at, pitch: 60, startTick: at * BEAT, durationTicks: (BEAT * 2) / 3 },
    { ...low, noteId: 101 + 2 * at, pitch: 62, startTick: at * BEAT + (BEAT * 2) / 3, durationTicks: BEAT / 3 },
  ]).flat();
  const slowSwung: ProjectView = { ...project, tempoBpm: 72, notes: swungEighths };
  const metal = lensOf("metal")!;

  async function openLenses(start: ProjectView) {
    const opened = await renderApp(start, []);
    await opened.user.click(strip().getByRole("button", { name: "Lens" }));
    await openLens(opened.user, "Metal");
    return { ...opened, lenses: within(screen.getByRole("region", { name: "Lenses" })) };
  }

  it("says first that picking one changes no notes, and gives each of a lens's parts its plain line", async () => {
    const { lenses } = await openLenses(project);

    expect(lenses.getByText("A lens tells Claude how a genre works. Picking one changes no notes.")).toBeTruthy();
    const parts = lenses.getByRole("list", { name: "What Metal will change" });
    for (const part of metal.parts) expect(parts.textContent).toContain(part.plain);
    expect(parts.textContent).toContain("Voice leading is checked by loose rules, with parallel fifths and parallel octaves no longer flagged.");
  });

  it("previews Metal on a slow, swung song before it is picked: the feel is outside its groove, and no tempo is named, as Metal states none (bug 383)", async () => {
    const { bridge, lenses, user } = await openLenses(slowSwung);

    const preview = within(lenses.getByRole("group", { name: "What Metal will change in this song" }));
    await user.click(preview.getByRole("button", { name: "What it will change in this song" }));

    expect(preview.queryByText(/this groove runs at/)).toBeNull();
    expect(preview.getByText(/^Your song's 8ths are swung; this groove is straight/)).toBeTruthy();
    expect(preview.getByText("Galant schemata: not offered.")).toBeTruthy();
    expect(bridge.lensCalls).toEqual([]);
  });

  it("previews a blend from the grid", async () => {
    const { lenses, user } = await openLenses(slowSwung);

    await user.click(lenses.getByRole("button", { name: "Blend…" }));
    const grid = within(lenses.getByRole("region", { name: "Blend" }));
    await user.selectOptions(grid.getByRole("combobox", { name: "Groove & drums" }), "Metal");
    expect(grid.getByLabelText("What Groove & drums, from Metal, will change").textContent).toBe(metal.parts.find((part) => part.kind === "groove")!.plain);
    await user.click(grid.getByRole("button", { name: "What it will change in this song" }));

    expect(grid.getByText(/^Your song's 8ths are swung; this groove is straight/)).toBeTruthy();
  });

  it("is only a preview: picking a lens after it changes no notes", async () => {
    const { bridge, lenses, user } = await openLenses(slowSwung);

    await user.click(within(lenses.getByRole("group", { name: "What Metal will change in this song" })).getByRole("button", { name: "What it will change in this song" }));
    await user.click(lenses.getByRole("radio", { name: "Metal" }));
    await strip().findByRole("button", { name: "Lens: Metal" });

    expect(bridge.lensCalls).toEqual(["metal"]);
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });
});

describe("asking Claude what a lens would change", () => {
  const metal = lensOf("metal")!;
  const slow: ProjectView = { ...project, tempoBpm: 72 };

  it("is a button: opening the panel or a preview asks Claude nothing", async () => {
    const { provider, user } = await renderApp(slow, []);

    await user.click(strip().getByRole("button", { name: "Lens" }));
    await openLens(user, "Metal");
    await user.click(within(screen.getByRole("group", { name: "What Metal will change in this song" })).getByRole("button", { name: "What it will change in this song" }));

    expect(provider.requests).toEqual([]);
  });

  it("sends one request per press, with the song, the lens and SAW's preview and no tools, and shows the answer in the chat as a list, changing nothing", async () => {
    const { bridge, provider, user } = await renderApp(slow, [says("Here is what I'd do:\n- Raise the tempo toward 170 bpm.\n- Double the Synth riff an octave down.")]);

    await user.click(strip().getByRole("button", { name: "Lens" }));
    await openLens(user, "Metal");
    await user.click(within(screen.getByRole("group", { name: "What Metal will change in this song" })).getByRole("button", { name: "Ask Claude what it would change" }));

    expect(await chat().findByText("Raise the tempo toward 170 bpm.")).toBeTruthy();
    expect(chat().getByText("Double the Synth riff an octave down.")).toBeTruthy();
    expect(chat().getByText(/What Metal would change, as Claude reads your song \(nothing has changed\)/)).toBeTruthy();
    expect(provider.requests).toHaveLength(1);
    const [request] = provider.requests;
    expect(request.system).toBe(LENS_CHANGES_SYSTEM);
    expect(request.tools).toEqual([]);
    expect(userText(request)).toMatch(/^<project_context>\n/);
    expect(userText(request)).toContain(lensBlock(metal));
    expect(userText(request)).toContain("- Nothing in this groove's tempo or feel differs from your song.");
    expect(bridge.lensCalls).toEqual([]);
    expect(bridge.commands).toEqual([]);
    expect(bridge.batches).toEqual([]);
  });
});
