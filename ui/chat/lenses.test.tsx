import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { LENS_SET_ASIDE, lensBlock, lensOf, lensTokens } from "../model/lenses";
import type { ModelRequest, ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, callOn, createScriptedProvider, says, spends, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const jazz = lensOf("jazz")!;
const country = lensOf("country")!;
const hipHop = lensOf("hip-hop")!;
const rnbGospel = lensOf("rnb-gospel")!;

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

  it("is set to hip-hop by Claude, which gets the Hip-hop card, also readable in the Lenses panel", async () => {
    const setHipHop: ToolCall = { id: "l1", name: "set_lens", input: { lens: "hip-hop" } };
    const { bridge, provider, user } = await renderApp(project, [asks(setHipHop), says("I set the lens to Hip-hop.")]);

    await askClaude(user, "a trap beat please", "I set the lens to Hip-hop.");

    expect(bridge.lensCalls).toEqual(["hip-hop"]);
    expect(toolResultsOf(provider.requests[1])[0]?.content).toContain(lensBlock(hipHop));
    await user.click(chat().getByRole("button", { name: "Lens: Hip-hop" }));
    const lenses = screen.getByRole("region", { name: "Lenses" });
    expect(within(lenses).getByLabelText("What the Hip-hop lens tells Claude").textContent).toContain(hipHop.card);
    expect((within(lenses).getByRole("radio", { name: "Hip-hop" }) as HTMLInputElement).checked).toBe(true);
  });

  it("is set to rnb-gospel by Claude, which gets the R&B & Gospel card, also readable in the Lenses panel", async () => {
    const setRnbGospel: ToolCall = { id: "l1", name: "set_lens", input: { lens: "rnb-gospel" } };
    const { bridge, provider, user } = await renderApp(project, [asks(setRnbGospel), says("I set the lens to R&B & Gospel.")]);

    await askClaude(user, "a neo-soul progression please", "I set the lens to R&B & Gospel.");

    expect(bridge.lensCalls).toEqual(["rnb-gospel"]);
    expect(toolResultsOf(provider.requests[1])[0].content).toContain(lensBlock(rnbGospel));
    await user.click(chat().getByRole("button", { name: "Lens: R&B & Gospel" }));
    const lenses = screen.getByRole("region", { name: "Lenses" });
    expect(within(lenses).getByLabelText("What the R&B & Gospel lens tells Claude").textContent).toContain(rnbGospel.card);
    expect((within(lenses).getByRole("radio", { name: "R&B & Gospel" }) as HTMLInputElement).checked).toBe(true);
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
});
