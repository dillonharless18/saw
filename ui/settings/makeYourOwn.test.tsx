import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { seededRandom } from "../testing/seededRandom";
import { colourThemeLine, type ColourTheme } from "../themes/colourTheme";
import { coloursStylesheet } from "../themes/coloursOnPage";
import { galleryColourTheme } from "../themes/gallery";
import { surprise } from "../themes/yours";
import { BEING_MADE, MakeYourOwn } from "./MakeYourOwn";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const sunset = galleryColourTheme("Sunset")!.theme!;
const forest = galleryColourTheme("Forest")!.theme!;
const graphite = galleryColourTheme("Graphite")!.theme!;
const DUSK = { name: "Dusk", line: colourThemeLine(sunset) };
const MOSS = { name: "Moss", line: colourThemeLine(forest) };

async function onAppearance(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(window).getByRole("tab", { name: "Appearance" }));
  return { bridge, window, user };
}

const gallery = (window: HTMLElement) => within(window).findByRole("listbox", { name: "Colour themes" });
const kept = async (window: HTMLElement) => within(await gallery(window)).getByRole("option", { selected: true }).textContent;
const making = (window: HTMLElement) => within(window).findByRole("group", { name: "Make your own" });
const strip = (window: HTMLElement, name: string) => within(window).getByRole<HTMLInputElement>("slider", { name });
const stylesheetOnThePage = () => document.getElementById("saw-colours")?.textContent ?? null;
const onThePage = () => document.documentElement.dataset.colourTheme ?? "SAW";
const button = (window: HTMLElement, name: string) => within(window).getByRole("button", { name });
const buttonSoon = (window: HTMLElement, name: string) => within(window).findByRole("button", { name });

async function openMaking(setUp?: (bridge: Fake) => void) {
  const opened = await onAppearance(setUp);
  await opened.user.click(await within(opened.window).findByRole("button", { name: "Make your own…" }));
  return { ...opened, panel: await making(opened.window) };
}

describe("Make your own…", () => {
  it("opens in the gallery's place on Background and Accent, starting from the kept theme, with three more strips behind More…", async () => {
    const { window, panel, user } = await openMaking((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });

    expect(within(window).queryByRole("listbox", { name: "Colour themes" })).toBeNull();
    expect(within(panel).getAllByRole("slider").map((each) => each.getAttribute("aria-label") ?? each.closest("label")!.textContent)).toEqual(["Background", "Accent"]);
    expect(strip(panel, "Background").value).toBe(String(sunset.backgroundHue));
    expect(strip(panel, "Accent").value).toBe(String(sunset.accentHue));

    await user.click(button(panel, "More…"));

    expect(strip(panel, "How much colour in the background").value).toBe(String(sunset.backgroundColour));
    expect(strip(panel, "Deeper or softer").value).toBe(String(sunset.depth));
    expect(strip(panel, "Notes").value).toBe(String(sunset.noteHue));
    expect(button(panel, "Fewer").getAttribute("aria-expanded")).toBe("true");
  });

  it("starts from Graphite's numbers when SAW's own colours are kept, which have none", async () => {
    const { panel } = await openMaking();

    expect(strip(panel, "Background").value).toBe(String(graphite.backgroundHue));
    expect(strip(panel, "Accent").value).toBe(String(graphite.accentHue));
  });

  it("puts the theme being made on the whole window after a pause, only the last of many quick moves, and keeps nothing", async () => {
    const { bridge, panel } = await openMaking();
    await waitFor(() => expect(onThePage()).toBe(BEING_MADE));
    const moved = (accentHue: number): ColourTheme => ({ ...graphite, accentHue });

    for (const accentHue of [10, 40, 70, 100, 130]) fireEvent.change(strip(panel, "Accent"), { target: { value: String(accentHue) } });

    expect(stylesheetOnThePage()).toBe(coloursStylesheet(graphite));
    await waitFor(() => expect(stylesheetOnThePage()).toBe(coloursStylesheet(moved(130))));
    expect(bridge.settingColourThemeCalls).toEqual([]);
    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
  });

  it("says what SAW turned and why, or that it turned nothing", async () => {
    const turned = await openMaking((bridge) => {
      bridge.keptColourTheme = "Forest";
    });
    await waitFor(() => expect(within(turned.panel).getByRole("status").textContent).toBe("In Dark, SAW turned this theme's accent 20° round the colour wheel, so that every colour that carries a meaning can still be seen and told apart."));
    cleanup();

    const plain = await openMaking();
    expect(within(plain.panel).getByRole("status").textContent).toBe("SAW turned nothing: every colour that carries a meaning can be seen and told apart.");
  });

  it("Close with nothing changed asks nothing, puts the kept theme back on the page, keeps nothing, and gives the keyboard back to Make your own…", async () => {
    const { bridge, window, panel, user } = await openMaking((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    await waitFor(() => expect(onThePage()).toBe(BEING_MADE));

    button(panel, "Close").focus();
    await user.keyboard("{Enter}");

    expect(await kept(window)).toBe("Sunset");
    expect(onThePage()).toBe("Sunset");
    expect(stylesheetOnThePage()).toBe(coloursStylesheet(sunset));
    expect(document.activeElement).toBe(button(window, "Make your own…"));
    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
  });

  it("Close with colours changed asks whether to keep them, with the keyboard on Keep, so Return keeps them as My theme", async () => {
    const { bridge, window, panel, user } = await openMaking((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    fireEvent.change(strip(panel, "Background"), { target: { value: "120" } });
    const made = { ...sunset, backgroundHue: 120 };

    await user.click(button(panel, "Close"));

    const question = within(panel).getByRole("group", { name: "Keep these colours?" });
    expect(question.textContent).toContain("Keep these colours? Keep saves them as “My theme”, which you can rename later.");
    expect(document.activeElement).toBe(within(question).getByRole("button", { name: "Keep" }));
    await user.keyboard("{Enter}");

    expect(bridge.keepingYourColourThemesCalls).toEqual([{ themes: [{ name: "My theme", line: colourThemeLine(made) }], colourTheme: "My theme" }]);
    expect(await kept(window)).toBe("My theme");
    await waitFor(() => expect(onThePage()).toBe("My theme"));
  });

  it("Don't Keep drops the colours being made and puts the kept theme back", async () => {
    const { bridge, window, panel, user } = await openMaking((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    fireEvent.change(strip(panel, "Background"), { target: { value: "120" } });

    await user.click(button(panel, "Close"));
    await user.click(button(panel, "Don't Keep"));

    expect(await kept(window)).toBe("Sunset");
    expect(onThePage()).toBe("Sunset");
    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
  });

  it("Escape on the question goes back to making, with the colours as they were", async () => {
    const { bridge, window, panel, user } = await openMaking();
    fireEvent.change(strip(panel, "Accent"), { target: { value: "200" } });

    await user.click(button(panel, "Close"));
    await user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Settings" })).toBe(window);
    expect(within(panel).queryByRole("group", { name: "Keep these colours?" })).toBeNull();
    expect(strip(panel, "Accent").value).toBe("200");
    expect(document.activeElement).toBe(button(panel, "Close"));
    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
  });

  const LEAVING: { way: string; leave(window: HTMLElement, user: ReturnType<typeof userEvent.setup>): Promise<void> }[] = [
    { way: "Done", leave: (window, user) => user.click(button(window, "Done")) },
    { way: "Escape", leave: async (_window, user) => user.keyboard("{Escape}") },
    { way: "another pane", leave: (window, user) => user.click(within(window).getByRole("tab", { name: "General" })) },
  ];

  it.each(LEAVING)("leaving by $way with colours changed keeps them as My theme without asking", async ({ leave }) => {
    const { bridge, window, panel, user } = await openMaking((bridge) => {
      bridge.yourColourThemesKept = [DUSK];
    });
    await user.click(button(panel, "Surprise me"));

    await leave(window, user);

    await waitFor(() => expect(bridge.keepingYourColourThemesCalls).toHaveLength(1));
    const [{ themes, colourTheme }] = bridge.keepingYourColourThemesCalls;
    expect(themes.map((each) => each.name)).toEqual(["Dusk", "My theme"]);
    expect(colourTheme).toBe("My theme");
    await waitFor(() => expect(onThePage()).toBe("My theme"));
  });

  it("leaving with nothing changed keeps nothing", async () => {
    const { bridge, window, user } = await openMaking();

    await user.click(button(window, "Done"));

    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
    expect(bridge.settingColourThemeCalls).toEqual([]);
  });

  it("leaving after Save as… keeps the named theme only once", async () => {
    const { bridge, window, panel, user } = await openMaking();
    fireEvent.change(strip(panel, "Accent"), { target: { value: "200" } });
    await user.click(button(panel, "Save as…"));
    await user.keyboard("Dawn{Enter}");
    await waitFor(() => expect(within(window).queryByRole("group", { name: "Make your own" })).toBeNull());

    await user.click(button(window, "Done"));

    expect(bridge.keepingYourColourThemesCalls.map(({ colourTheme }) => colourTheme)).toEqual(["Dawn"]);
  });

  it("Save as… keeps it under a name, first My theme, and it joins the gallery after SAW's sixteen, kept", async () => {
    const { bridge, window, panel, user } = await openMaking();
    fireEvent.change(strip(panel, "Accent"), { target: { value: "200" } });
    const made = { ...graphite, accentHue: 200 };

    await user.click(button(panel, "Save as…"));
    const name = within(panel).getByRole<HTMLInputElement>("textbox", { name: "Name for this colour theme" });
    expect(name.value).toBe("My theme");
    await user.keyboard("{Enter}");

    expect(bridge.keepingYourColourThemesCalls).toEqual([{ themes: [{ name: "My theme", line: colourThemeLine(made) }], colourTheme: "My theme" }]);
    const tiles = within(await gallery(window)).getAllByRole("option");
    expect(tiles).toHaveLength(17);
    expect(tiles[16].textContent).toBe("My theme");
    expect(await kept(window)).toBe("My theme");
    await waitFor(() => expect(onThePage()).toBe("My theme"));
    expect(stylesheetOnThePage()).toBe(coloursStylesheet(made));
    expect(within(window).getByRole("status").textContent).toMatch(/^My theme\. One of yours\./);
  });

  it("adds to your themes as SAW keeps them now, not as last heard, so a theme kept a moment before is not lost", async () => {
    const { bridge, panel, user } = await openMaking();
    bridge.yourColourThemesKept = [DUSK];

    await user.click(button(panel, "Save as…"));
    await user.keyboard("{Enter}");

    expect(bridge.keepingYourColourThemesCalls.map(({ themes }) => themes.map((each) => each.name))).toEqual([["Dusk", "My theme"]]);
  });

  it("refuses a name that is taken, in words, and stays open", async () => {
    const { bridge, panel, user } = await openMaking((bridge) => {
      bridge.yourColourThemesKept = [DUSK];
    });

    await user.click(button(panel, "Save as…"));
    const name = within(panel).getByRole("textbox", { name: "Name for this colour theme" });
    await user.clear(name);
    await user.type(name, "dusk{Enter}");

    expect((await screen.findByRole("alert")).textContent).toBe("You already have a colour theme called Dusk; pick another name.");
    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
    expect(await making(screen.getByRole("dialog", { name: "Settings" }))).toBeTruthy();
  });

  it("says why SAW could not keep it, and stays open", async () => {
    const { panel, user } = await openMaking((bridge) => {
      bridge.yourColourThemesRefusal = "SAW could not keep this setting for the next launch: disk full";
    });

    await user.click(button(panel, "Save as…"));
    await user.keyboard("{Enter}");

    expect((await screen.findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect(within(panel).getByRole("textbox", { name: "Name for this colour theme" })).toBeTruthy();
  });

  it("Bolder contrast is the theme's seventh number", async () => {
    const { bridge, panel, user } = await openMaking();

    await user.click(within(panel).getByRole("checkbox", { name: "Bolder contrast" }));
    await user.click(button(panel, "Save as…"));
    await user.keyboard("{Enter}");

    expect(bridge.keepingYourColourThemesCalls[0].themes[0].line).toBe(colourThemeLine({ ...graphite, contrast: "bolder" }));
  });
});

describe("Surprise me", () => {
  it("sets every strip afresh, keeping the contrast chosen", async () => {
    const onTryOn = vi.fn();
    render(<MakeYourOwn start={{ ...graphite, contrast: "bolder" }} side="dark" yours={[]} onTryOn={onTryOn} onChange={async () => true} onClose={() => {}} random={seededRandom(3)} />);
    const panel = screen.getByRole("group", { name: "Make your own" });
    const user = userEvent.setup();

    await user.click(button(panel, "Surprise me"));
    await user.click(button(panel, "More…"));

    const expected = surprise(seededRandom(3), "bolder");
    expect(strip(panel, "Background").value).toBe(String(expected.backgroundHue));
    expect(strip(panel, "Accent").value).toBe(String(expected.accentHue));
    expect(strip(panel, "How much colour in the background").value).toBe(String(expected.backgroundColour));
    expect(strip(panel, "Deeper or softer").value).toBe(String(expected.depth));
    expect(strip(panel, "Notes").value).toBe(String(expected.noteHue));
    expect(within(panel).getByRole<HTMLInputElement>("checkbox", { name: "Bolder contrast" }).checked).toBe(true);
    await waitFor(() => expect(onTryOn).toHaveBeenLastCalledWith({ name: BEING_MADE, says: "Being made", theme: expected }));
  });
});

describe("your colour themes in the gallery", () => {
  const withYours = (bridge: Fake) => {
    bridge.yourColourThemesKept = [DUSK, MOSS];
    bridge.keptColourTheme = "Moss";
  };

  it("are kept from launch: the kept one of yours is on the page and marked in the gallery", async () => {
    const { window } = await onAppearance(withYours);

    expect(within(await gallery(window)).getAllByRole("option").slice(16).map((each) => each.textContent)).toEqual(["Dusk", "Moss"]);
    expect(await kept(window)).toBe("Moss");
    expect(onThePage()).toBe("Moss");
    expect(stylesheetOnThePage()).toBe(coloursStylesheet(forest));
  });

  it("offer Rename… and Delete… for the kept one only when it is yours", async () => {
    const { window, user } = await onAppearance(withYours);

    expect(await buttonSoon(window, "Rename Moss")).toBeTruthy();
    await user.click(within(await gallery(window)).getByRole("option", { name: "Sunset" }));

    expect(within(window).queryByRole("button", { name: /^Rename/ })).toBeNull();
    expect(within(window).queryByRole("button", { name: /^Delete/ })).toBeNull();
  });

  it("renames the kept one, which stays kept under its new name", async () => {
    const { bridge, window, user } = await onAppearance(withYours);

    await user.click(await buttonSoon(window, "Rename Moss"));
    const name = within(window).getByRole("textbox", { name: "New name for Moss" });
    await user.clear(name);
    await user.type(name, "Lichen{Enter}");

    await waitFor(() => expect(bridge.keepingYourColourThemesCalls).toEqual([{ themes: [DUSK, { ...MOSS, name: "Lichen" }], colourTheme: "Lichen" }]));
    await waitFor(async () => expect(await kept(window)).toBe("Lichen"));
    expect(onThePage()).toBe("Lichen");
  });

  it("gives the keyboard back to Rename… after a rename or a Cancel from the keyboard", async () => {
    const { window, user } = await onAppearance(withYours);

    await user.click(await buttonSoon(window, "Rename Moss"));
    await user.keyboard("{Tab}{Tab}{Enter}");
    await waitFor(() => expect(document.activeElement).toBe(button(window, "Rename Moss")));

    await user.keyboard("{Enter}");
    const name = within(window).getByRole("textbox", { name: "New name for Moss" });
    await user.clear(name);
    await user.type(name, "Lichen{Enter}");
    await waitFor(() => expect(document.activeElement).toBe(button(window, "Rename Lichen")));
  });

  it("asks before deleting, with the keyboard on Keep it, so Return keeps it and gives the keyboard back to Delete…", async () => {
    const { bridge, window, user } = await onAppearance(withYours);

    await user.click(await buttonSoon(window, "Delete Moss"));
    const question = within(window).getByRole("group", { name: "Delete Moss?" });
    expect(within(question).getByText("Delete Moss? It cannot be brought back, and SAW goes back to its own colours.")).toBeTruthy();
    expect(document.activeElement).toBe(within(question).getByRole("button", { name: "Keep it" }));

    await user.keyboard("{Enter}");

    expect(within(window).queryByRole("group", { name: "Delete Moss?" })).toBeNull();
    expect(bridge.keepingYourColourThemesCalls).toEqual([]);
    await waitFor(() => expect(document.activeElement).toBe(button(window, "Delete Moss")));
  });

  it("deletes when Delete is pressed, and SAW goes back to its own colours", async () => {
    const { bridge, window, user } = await onAppearance(withYours);

    await user.click(await buttonSoon(window, "Delete Moss"));
    await user.click(within(within(window).getByRole("group", { name: "Delete Moss?" })).getByRole("button", { name: "Delete" }));

    await waitFor(() => expect(bridge.keepingYourColourThemesCalls).toEqual([{ themes: [DUSK], colourTheme: "SAW" }]));
    await waitFor(async () => expect(within(await gallery(window)).getAllByRole("option")).toHaveLength(17));
    expect(await kept(window)).toBe("SAW");
    expect(stylesheetOnThePage()).toBeNull();
  });
});
