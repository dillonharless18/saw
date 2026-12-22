import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { BLEND_LIMIT, LENS_SET_ASIDE, lensBlock, lensOf, lensTokens } from "../model/lenses";
import type { ModelRequest, ToolCall } from "../model/provider";
import { setLensTool } from "../model/tools";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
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

    await user.click(chat().getByRole("button", { name: "Lens" }));
    const lenses = screen.getByRole("region", { name: "Lenses" });
    expect(within(lenses).getByLabelText("What the Country lens tells Claude").textContent).toContain(country.card);
    expect((within(lenses).getByRole("radio", { name: "No lens" }) as HTMLInputElement).checked).toBe(true);
    await user.click(within(lenses).getByRole("radio", { name: "Jazz" }));

    expect(bridge.lensCalls).toEqual(["jazz"]);
    expect(await chat().findByRole("button", { name: "Lens: Jazz" })).toBeTruthy();
    expect((within(lenses).getByRole("radio", { name: "Jazz" }) as HTMLInputElement).checked).toBe(true);
    expect(within(lenses).getByText(new RegExp(`About ${lensTokens(jazz)} tokens, sent once`))).toBeTruthy();
  });

  it("can be set by Claude, which gets the card at once, and the chat says it was set", async () => {
    const setCountry: ToolCall = { id: "l1", name: "set_lens", input: { lens: "country" } };
    const { bridge, provider, user } = await renderApp(project, [asks(setCountry), says("I set the lens to Country."), says("Sure.")]);

    await askClaude(user, "it's a country song", "I set the lens to Country.");

    expect(bridge.lensCalls).toEqual(["country"]);
    expect(toolResultsOf(provider.requests[1])[0]?.content).toContain(lensBlock(country));
    expect(chat().getByText("Set the project's lens to Country")).toBeTruthy();
    expect(chat().getByRole("button", { name: "Lens: Country" })).toBeTruthy();

    await askClaude(user, "and the chorus?", "Sure.");

    expect(JSON.stringify(provider.requests[2].messages).split("Tools this lens leans on").length).toBe(2);
    expect(userText(provider.requests[2])).not.toContain("<lens");
  });

  it.each([
    { id: "hip-hop", asked: "a trap beat please" },
    { id: "rnb-gospel", asked: "a neo-soul progression please" },
    { id: "latin", asked: "a reggaeton beat please" },
    { id: "metal", asked: "a thrash riff please" },
  ])("is set to $id by Claude, which gets its card, also readable in the Lenses panel", async ({ id, asked }) => {
    const lens = lensOf(id)!;
    const setLens: ToolCall = { id: "l1", name: "set_lens", input: { lens: id } };
    const { bridge, provider, user } = await renderApp(project, [asks(setLens), says(`I set the lens to ${lens.name}.`)]);

    await askClaude(user, asked, `I set the lens to ${lens.name}.`);

    expect(bridge.lensCalls).toEqual([id]);
    expect(toolResultsOf(provider.requests[1])[0]?.content).toContain(lensBlock(lens));
    await user.click(chat().getByRole("button", { name: `Lens: ${lens.name}` }));
    const lenses = screen.getByRole("region", { name: "Lenses" });
    expect(within(lenses).getByLabelText(`What the ${lens.name} lens tells Claude`).textContent).toContain(lens.card);
    expect((within(lenses).getByRole("radio", { name: lens.name }) as HTMLInputElement).checked).toBe(true);
  });

  it("sends the card once, and says once that it was taken away when the user picks no lens", async () => {
    const { user, provider } = await renderApp({ ...project, lens: "jazz" }, [says("One."), says("Two."), says("Three.")]);

    await askClaude(user, "first", "One.");
    await askClaude(user, "second", "Two.");
    await user.click(chat().getByRole("button", { name: "Lens: Jazz" }));
    await user.click(within(screen.getByRole("region", { name: "Lenses" })).getByRole("radio", { name: "No lens" }));
    await user.click(await chat().findByRole("button", { name: "Lens" }));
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
      expect(chat().getByText(`Set the project's lens to a blend: Jazz bass, Metal groove & drums, Rock harmony, Jazz harmony`)).toBeTruthy();
    });

    it("is kept by the project, sent once with the next message and shown, checked, in the Lenses panel", async () => {
      const { provider, user } = await renderApp({ ...project, lens: jazzMetal }, [says("One."), says("Two.")]);

      await askClaude(user, "first", "One.");
      await askClaude(user, "second", "Two.");

      expect(userText(provider.requests[0])).toContain(lensBlock(lensOf(jazzMetal)!));
      expect(userText(provider.requests[1])).not.toContain("<lens");
      await user.click(chat().getByRole("button", { name: `Lens: ${jazzMetal.name}` }));
      const lenses = screen.getByRole("region", { name: "Lenses" });
      expect((within(lenses).getByRole("radio", { name: `Blend: ${jazzMetal.name}` }) as HTMLInputElement).checked).toBe(true);
      expect(within(lenses).getByLabelText("What the blend tells Claude").textContent).toBe(lensOf(jazzMetal)!.card);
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
