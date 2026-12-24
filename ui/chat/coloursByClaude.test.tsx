import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";

afterEach(cleanup);

const RED_PEN = "saw-theme:1:88:55:-20:25:100:255:n";

const coloursCall = (id: string, colours: string): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", colours },
});

async function renderApp(scripts: Script[], bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const onThePage = () => document.documentElement.dataset.colourTheme ?? "SAW";
const card = (name: string) => screen.findByRole("group", { name: `Colours changed: ${name}` });
const toldClaude = (provider: ReturnType<typeof createScriptedProvider>) => JSON.stringify(provider.requests[1].messages.at(-1));

describe("Claude changes SAW's colours", () => {
  it("is offered one field for it, described in the tool and not in the system prompt", async () => {
    const { provider, user } = await renderApp([says("Hello.")]);

    await askClaude(user, "hi", "Hello.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as { properties: Record<string, { type: string; description: string }> };
    expect(offered.properties.colours.type).toBe("string");
    expect(offered.properties.colours.description).toContain('"saw-theme:" line');
    expect(provider.requests[0].system).not.toContain("set_view theme");
    expect(provider.requests[0].system).not.toContain("saw-theme");
  });

  it("picks a gallery theme by name: kept for SAW, on the page, told to Claude, with a card of two buttons", async () => {
    const { bridge, provider, user } = await renderApp([asks(coloursCall("c1", "sunset")), says("A plum dusk.")]);

    await askClaude(user, "make it look like a sunset", "A plum dusk.");

    expect(bridge.settingColourThemeCalls).toEqual(["Sunset"]);
    await waitFor(() => expect(onThePage()).toBe("Sunset"));
    expect(toldClaude(provider)).toContain('The colours are Sunset now, kept for SAW as a whole and not an undo step; before, they were \\"SAW\\"');
    const sunset = await card("Sunset");
    expect(within(sunset).getByText("Kept for SAW as a whole.")).toBeTruthy();
    expect(within(sunset).getAllByRole("button").map((each) => each.textContent)).toEqual(["Keep", "Put the old one back"]);
  });

  it("makes a theme from a line: kept as the line, on the page, and the card offers Save as…", async () => {
    const { bridge, provider, user } = await renderApp([asks(coloursCall("c1", `${RED_PEN} Red pen`)), says("Cream paper and a red pen.")]);

    await askClaude(user, "cream paper and a red pen", "Cream paper and a red pen.");

    expect(bridge.settingColourThemeCalls).toEqual([RED_PEN]);
    await waitFor(() => expect(onThePage()).toBe(RED_PEN));
    expect(toldClaude(provider)).toMatch(/The colours are Red pen now.*save them under a name.*SAW turned Red pen's accent \d+°/);
    expect(within(await card("Red pen")).getAllByRole("button").map((each) => each.textContent)).toEqual(["Keep", "Put the old one back", "Save as…"]);
  });

  it("puts the old colours back from the card", async () => {
    const bridge = createFakeBridge(project);
    bridge.keptColourTheme = "Ocean";
    const { user } = await renderApp([asks(coloursCall("c1", "Sunset")), says("Done.")], bridge);
    await askClaude(user, "a sunset", "Done.");

    await user.click(within(await card("Sunset")).getByRole("button", { name: "Put the old one back" }));

    await waitFor(() => expect(bridge.keptColourTheme).toBe("Ocean"));
    expect(onThePage()).toBe("Ocean");
    expect(within(await card("Sunset")).getByText("The colours before are back.")).toBeTruthy();
    expect(within(await card("Sunset")).queryAllByRole("button")).toEqual([]);
  });

  it("keeps them from the card, changing nothing", async () => {
    const { bridge, user } = await renderApp([asks(coloursCall("c1", "Sunset")), says("Done.")]);
    await askClaude(user, "a sunset", "Done.");

    await user.click(within(await card("Sunset")).getByRole("button", { name: "Keep" }));

    expect(await within(await card("Sunset")).findByText("Kept.")).toBeTruthy();
    expect(bridge.settingColourThemeCalls).toEqual(["Sunset"]);
  });

  it("saves a made theme under a name from the card, Claude's name to start, and it joins your themes, kept by name", async () => {
    const { bridge, user } = await renderApp([asks(coloursCall("c1", `${RED_PEN} Red pen`)), says("Done.")]);
    await askClaude(user, "cream paper and a red pen", "Done.");
    const redPen = await card("Red pen");

    await user.click(within(redPen).getByRole("button", { name: "Save as…" }));
    const name = within(redPen).getByRole("textbox", { name: "Name for this colour theme" });
    expect((name as HTMLInputElement).value).toBe("Red pen");
    await user.click(within(redPen).getByRole("button", { name: "Save" }));

    await waitFor(() => expect(bridge.yourColourThemesKept).toEqual([{ name: "Red pen", line: RED_PEN }]));
    expect(bridge.keptColourTheme).toBe("Red pen");
    expect(await within(redPen).findByText("Saved as Red pen, with your colour themes in Settings ▸ Appearance.")).toBeTruthy();
  });

  it("starts Save as… from a free name when Claude's is taken, and gives the keys back to Save as… when cancelled from the keyboard", async () => {
    const bridge = createFakeBridge(project);
    bridge.yourColourThemesKept = [{ name: "Red pen", line: "saw-theme:1:10:10:0:200:100:100:n" }];
    const { user } = await renderApp([asks(coloursCall("c1", `${RED_PEN} Red pen`)), says("Done.")], bridge);
    await askClaude(user, "cream paper and a red pen", "Done.");
    const redPen = await card("Red pen");

    await user.click(within(redPen).getByRole("button", { name: "Save as…" }));
    expect((within(redPen).getByRole("textbox", { name: "Name for this colour theme" }) as HTMLInputElement).value).toBe("My theme");
    within(redPen).getByRole("button", { name: "Cancel" }).focus();
    await user.keyboard("{Enter}");

    await waitFor(() => expect(document.activeElement).toBe(within(redPen).getByRole("button", { name: "Save as…" })));
  });

  it("offers no buttons once the colours change elsewhere", async () => {
    const { bridge, user } = await renderApp([asks(coloursCall("c1", "Sunset")), says("Done.")]);
    await askClaude(user, "a sunset", "Done.");

    await act(() => bridge.setColourTheme("Forest"));

    expect(await within(await card("Sunset")).findByText("The colours have changed since.")).toBeTruthy();
    expect(within(await card("Sunset")).queryAllByRole("button")).toEqual([]);
  });

  it("refuses a name SAW does not know, with every name and how to write a line, and changes nothing else in the call", async () => {
    const { bridge, provider, user } = await renderApp([
      asks({ id: "c1", name: "set_view", input: { track: "", grid: "unchanged", select: "unchanged", colours: "Sunrise", metronome: "on" } }),
      says("No such theme."),
    ]);

    await askClaude(user, "make it a sunrise", "No such theme.");

    const told = toldClaude(provider);
    expect(told).toContain('There is no colour theme called \\"Sunrise\\"');
    expect(told).toContain('\\"Sunset\\"');
    expect(told).toContain("saw-theme:1:");
    expect(bridge.settingColourThemeCalls).toEqual([]);
    expect(bridge.settingsCalls).toEqual([]);
    expect(screen.queryByRole("group", { name: /Colours changed/ })).toBeNull();
  });
});
