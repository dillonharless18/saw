import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { createScriptedProvider } from "../testing/scriptedProvider";
import { coloursOf } from "../themes/coloursOf";
import { coloursStylesheet } from "../themes/coloursOnPage";
import { galleryColourTheme } from "../themes/gallery";

afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

async function openSettings(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge();
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  return { bridge, window, user: userEvent.setup() };
}

async function onAppearance(setUp: (bridge: Fake) => void = () => {}) {
  const opened = await openSettings(setUp);
  await opened.user.click(within(opened.window).getByRole("tab", { name: "Appearance" }));
  return opened;
}

const checkbox = (window: HTMLElement, name: string) => within(window).findByRole<HTMLInputElement>("checkbox", { name });

describe("the Settings window", () => {
  it("opens from SAW ▸ Settings… on the General pane", async () => {
    const { window } = await openSettings();

    const tabs = within(window).getAllByRole("tab");
    expect(tabs.map((tab) => tab.textContent)).toEqual(["General", "Sound", "Appearance", "Claude", "Claude's Memory", "AI Apps", "Beatbox"]);
    expect(within(window).getByRole("tab", { selected: true }).textContent).toBe("General");
    expect(within(window).getByRole("tabpanel", { name: "General" })).toBeTruthy();
  });

  it("is one window: choosing Settings again keeps it and brings it to the front, with the focus in it", async () => {
    const { bridge, window, user } = await openSettings();
    await user.click(within(window).getByRole("tab", { name: "Claude" }));
    (document.activeElement as HTMLElement).blur();

    act(() => bridge.chooseSettingsFromMenu());

    expect(screen.getAllByRole("dialog", { name: "Settings" })).toHaveLength(1);
    expect(within(within(window).getByRole("tablist", { name: "Panes" })).getByRole("tab", { selected: true }).textContent).toBe("Claude");
    await waitFor(() => expect(window.contains(document.activeElement)).toBe(true));
  });

  it("closes with Done and with Escape", async () => {
    const { bridge, window, user } = await openSettings();

    await user.click(within(window).getByRole("button", { name: "Done" }));
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();

    act(() => bridge.chooseSettingsFromMenu());
    await screen.findByRole("dialog", { name: "Settings" });
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });
});

describe("General: Ask Before Discarding a Proposal", () => {
  it("shows the setting as kept and sets it", async () => {
    const { bridge, window, user } = await openSettings((fake) => {
      fake.asking = false;
    });
    const box = await checkbox(window, "Ask Before Discarding a Proposal");
    await waitFor(() => expect(box.checked).toBe(false));

    await user.click(box);

    expect(bridge.settingAskingCalls).toEqual([true]);
    await waitFor(() => expect(box.checked).toBe(true));
  });

  it("shows a change made elsewhere, such as the discard prompt's Don't ask again", async () => {
    const { bridge, window } = await openSettings();
    const box = await checkbox(window, "Ask Before Discarding a Proposal");
    await waitFor(() => expect(box.checked).toBe(true));

    act(() => bridge.askingChangeHeard(false));

    expect(box.checked).toBe(false);
  });
});

describe("General: Undo Claude's Mix Changes", () => {
  it("shows the setting as kept and sets it", async () => {
    const { bridge, window, user } = await openSettings((fake) => {
      fake.mixUndo = true;
    });
    const box = await checkbox(window, "Undo Claude's Mix Changes");
    await waitFor(() => expect(box.checked).toBe(true));

    await user.click(box);

    expect(bridge.settingMixUndoCalls).toEqual([false]);
    await waitFor(() => expect(box.checked).toBe(false));
  });

  it("stays as it was and says why when the setting cannot be kept", async () => {
    const { window, user } = await openSettings((fake) => {
      fake.setUndoingClaudesMixChanges = () => Promise.reject("SAW could not keep this setting for the next launch: disk full");
    });
    const box = await checkbox(window, "Undo Claude's Mix Changes");

    await user.click(box);

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect(box.checked).toBe(false);
  });

  it("says what it does when the read fails", async () => {
    const { window } = await openSettings((fake) => {
      fake.undoingClaudesMixChanges = () => Promise.reject(new Error("the settings file could not be read"));
    });

    expect((await within(window).findByRole("alert")).textContent).toContain("the settings file could not be read");
  });
});

describe("AI Apps: Let AI Apps Connect and the apps allowed", () => {
  it("holds the switch, set as kept, and the apps allowed", async () => {
    const { window, user } = await openSettings((fake) => {
      fake.aiAppsNow = { ...fake.aiAppsNow, on: true, apps: [{ name: "Cursor", connected: false }] };
    });
    await user.click(within(window).getByRole("tab", { name: "AI Apps" }));

    expect((await checkbox(window, "Let AI Apps Connect")).checked).toBe(true);
    expect(within(window).getByRole("button", { name: "Take Back Cursor" })).toBeTruthy();
  });
});

describe("the keyboard and a screen reader", () => {
  const entry = (window: HTMLElement, name: string) => within(window).getByRole("tab", { name });

  it("starts on the chosen entry, so Down and Up move through the list as soon as Settings opens", async () => {
    const { window, user } = await openSettings();
    await waitFor(() => expect(document.activeElement).toBe(entry(window, "General")));

    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toBe(entry(window, "Sound"));
    expect(within(window).getByRole("tabpanel", { name: "Sound" })).toBeTruthy();

    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(document.activeElement).toBe(entry(window, "Beatbox"));

    await user.keyboard("{Home}");
    expect(document.activeElement).toBe(entry(window, "General"));
    await user.keyboard("{End}{ArrowDown}");
    expect(document.activeElement).toBe(entry(window, "General"));
  });

  it("leaves Left and Right alone in the list", async () => {
    const { window, user } = await openSettings();
    await waitFor(() => expect(document.activeElement).toBe(entry(window, "General")));

    await user.keyboard("{ArrowRight}{ArrowLeft}");

    expect(entry(window, "General").getAttribute("aria-selected")).toBe("true");
  });

  it("goes with Tab from the list into Claude: what Claude has cost, its model, its effort, the small-jobs switch, then Done", async () => {
    const { window, user } = await openSettings();
    await waitFor(() => expect(document.activeElement).toBe(entry(window, "General")));

    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(document.activeElement).toBe(entry(window, "Claude"));
    const model = await within(window).findByRole("radio", { name: "Opus 5.6" });
    const effort = within(window).getByRole("radio", { name: "Medium" });
    const smallJobs = await checkbox(window, "Cheaper Model for Small Jobs");

    await user.tab();
    expect(document.activeElement).toBe(within(within(window).getByRole("group", { name: "What Claude cost this session" })).getByText(/^This session:/));
    await user.tab();
    expect(document.activeElement).toBe(model);
    await user.tab();
    expect(document.activeElement).toBe(effort);
    await user.tab();
    expect(document.activeElement).toBe(smallJobs);
    await user.tab();
    expect(document.activeElement).toBe(within(window).getByRole("button", { name: "Done" }));
  });

  it("goes with Tab from the list into Claude's Memory: what a reopened project brings back, the remembering switch, then Done", async () => {
    const { window, user } = await openSettings();
    await waitFor(() => expect(document.activeElement).toBe(entry(window, "General")));

    await user.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(document.activeElement).toBe(entry(window, "Claude's Memory"));
    const onReopen = await within(window).findByRole("radio", { name: "Summary" });
    const remembering = await checkbox(window, "Remember My Preferences");

    await user.tab();
    expect(document.activeElement).toBe(onReopen);
    await user.tab();
    expect(document.activeElement).toBe(remembering);
    await user.tab();
    expect(document.activeElement).toBe(within(window).getByRole("button", { name: "Done" }));
  });

  it("give every pane's switch a name read aloud", async () => {
    const { window, user } = await openSettings();

    for (const [pane, name] of [
      ["General", "Ask Before Discarding a Proposal"],
      ["General", "Undo Claude's Mix Changes"],
      ["Claude", "Cheaper Model for Small Jobs"],
      ["Claude's Memory", "Remember My Preferences"],
      ["AI Apps", "Let AI Apps Connect"],
    ] as const) {
      await user.click(entry(window, pane));
      expect(await checkbox(window, name)).toBeTruthy();
    }
  });
});

describe("Sound: the metronome's click", () => {
  const slider = (window: HTMLElement, name: string) => within(window).findByRole<HTMLInputElement>("slider", { name });

  async function onSound(setUp: (bridge: Fake) => void = () => {}) {
    const opened = await openSettings(setUp);
    await opened.user.click(within(opened.window).getByRole("tab", { name: "Sound" }));
    return opened;
  }

  it("shows the click as kept, each slider labelled with its range and value", async () => {
    const { window } = await onSound((bridge) => {
      bridge.click = { volume: 40, semitones: -3, lengthMs: 60 };
    });

    const volume = await slider(window, "Volume");
    const pitch = await slider(window, "Pitch");
    const length = await slider(window, "Length");
    expect([volume.value, volume.min, volume.max, volume.getAttribute("aria-valuetext")]).toEqual(["40", "0", "100", "40%"]);
    expect([pitch.value, pitch.min, pitch.max, pitch.getAttribute("aria-valuetext")]).toEqual(["-3", "-12", "12", "-3 semitones"]);
    expect([length.value, length.min, length.max, length.getAttribute("aria-valuetext")]).toEqual(["60", "10", "100", "60 ms"]);
  });

  it("keeps each slider's change at once, leaving the other two as they were", async () => {
    const { bridge, window } = await onSound();

    fireEvent.change(await slider(window, "Pitch"), { target: { value: "1" } });
    fireEvent.change(await slider(window, "Pitch"), { target: { value: "2" } });
    fireEvent.change(await slider(window, "Volume"), { target: { value: "60" } });

    expect(bridge.settingClickCalls).toEqual([
      { volume: 100, semitones: 1, lengthMs: 30 },
      { volume: 100, semitones: 2, lengthMs: 30 },
      { volume: 60, semitones: 2, lengthMs: 30 },
    ]);
    expect(within(window).getByText("+2 semitones")).toBeTruthy();
    expect(within(window).getByText("60%")).toBeTruthy();
  });

  it("shows a change made elsewhere, such as Claude's, so the next slider move keeps it", async () => {
    const { bridge, window } = await onSound();
    await slider(window, "Volume");

    await act(() => bridge.setClickSound({ volume: 40, semitones: -3, lengthMs: 30 }));
    fireEvent.change(await slider(window, "Length"), { target: { value: "60" } });

    expect(bridge.settingClickCalls.at(-1)).toEqual({ volume: 40, semitones: -3, lengthMs: 60 });
    expect((await slider(window, "Volume")).value).toBe("40");
  });

  it("plays a bar with Try", async () => {
    const { bridge, window, user } = await onSound();

    await user.click(within(window).getByRole("button", { name: "Try" }));

    expect(bridge.clicksTried).toBe(1);
  });

  it("says why a change could not be kept and puts the slider back", async () => {
    const { window } = await onSound((bridge) => {
      bridge.clickRefused = "SAW could not keep this setting for the next launch: disk full";
    });

    const length = await slider(window, "Length");
    fireEvent.change(length, { target: { value: "31" } });

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect(length.value).toBe("30");
  });
});

describe("Appearance: Brightness", () => {
  const choice = (window: HTMLElement, name: string) => within(window).findByRole("button", { name });
  const pressed = (button: HTMLElement) => button.getAttribute("aria-pressed");

  it("offers Follow My Mac, Light and Dark in one row under Brightness, with the kept one lit", async () => {
    const { window } = await onAppearance((bridge) => {
      bridge.keptTheme = "dark";
    });

    const group = await within(window).findByRole("group", { name: "Brightness" });
    expect(within(group).getAllByRole("button").map((each) => [each.textContent, pressed(each)])).toEqual([
      ["Follow My Mac", "false"],
      ["Light", "false"],
      ["Dark", "true"],
    ]);
    expect(group.getAttribute("aria-describedby")).toBeTruthy();
  });

  it("keeps the one picked, and the page shows it at once", async () => {
    const { bridge, window, user } = await onAppearance();

    await user.click(await choice(window, "Light"));

    expect(bridge.settingThemeCalls).toEqual(["light"]);
    expect(pressed(await choice(window, "Light"))).toBe("true");
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("shows a theme set elsewhere, such as by Claude", async () => {
    const { bridge, window } = await onAppearance();
    await choice(window, "Follow My Mac");

    await act(() => bridge.setTheme("dark"));

    expect(pressed(await choice(window, "Dark"))).toBe("true");
  });

  it("says why it could not be kept and keeps the one before", async () => {
    const { window, user } = await onAppearance((bridge) => {
      bridge.themeRefusal = "SAW could not keep this setting for the next launch: disk full";
    });

    await user.click(await choice(window, "Light"));

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect(pressed(await choice(window, "Follow My Mac"))).toBe("true");
  });
});

describe("Appearance: Colours", () => {
  const SIXTEEN = ["SAW", "Graphite", "Midnight", "Synthwave", "Sunset", "Tape", "Forest", "Ocean", "Ember", "Lavender", "Mint", "Rose", "Sand", "Arctic", "Ink", "Bold"];
  const gallery = (window: HTMLElement) => within(window).findByRole("listbox", { name: "Colours" });
  const tile = async (window: HTMLElement, name: string) => within(await gallery(window)).getByRole("option", { name });
  const kept = async (window: HTMLElement) => within(await gallery(window)).getByRole("option", { selected: true }).textContent;
  const onThePage = () => document.documentElement.dataset.colourTheme ?? "SAW";
  const stylesheetOnThePage = () => document.getElementById("saw-colours")?.textContent ?? null;
  const shownLine = (window: HTMLElement) => window.querySelector(".colour-theme-shown")?.textContent;
  const sunset = galleryColourTheme("Sunset")!.theme!;

  it("shows the sixteen colour themes six across, SAW first, with the kept one marked", async () => {
    const { window } = await onAppearance((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });

    const list = await gallery(window);
    expect(within(list).getAllByRole("option").map((each) => each.textContent)).toEqual(SIXTEEN);
    expect(list.style.gridTemplateColumns).toMatch(/^repeat\(6, /);
    expect(await kept(window)).toBe("Sunset");
  });

  it("starts a new install on SAW, with nothing put on the page", async () => {
    const { window } = await onAppearance();

    expect(await kept(window)).toBe("SAW");
    expect(stylesheetOnThePage()).toBeNull();
    expect(document.documentElement.dataset.colourTheme).toBeUndefined();
  });

  it("keeps the one clicked, and the page shows it at once in both brightnesses", async () => {
    const { bridge, window, user } = await onAppearance();

    await user.click(await tile(window, "Sunset"));

    expect(bridge.settingColourThemeCalls).toEqual(["Sunset"]);
    expect(await kept(window)).toBe("Sunset");
    expect(stylesheetOnThePage()).toBe(coloursStylesheet(sunset));
    expect(stylesheetOnThePage()).toContain(':root[data-theme="light"] {');
  });

  it("goes back to exactly SAW's look when SAW is clicked", async () => {
    const { window, user } = await onAppearance((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    await waitFor(() => expect(onThePage()).toBe("Sunset"));

    await user.click(await tile(window, "SAW"));
    await user.unhover(await tile(window, "SAW"));

    expect(await kept(window)).toBe("SAW");
    expect(stylesheetOnThePage()).toBeNull();
    expect(document.documentElement.dataset.colourTheme).toBeUndefined();
  });

  it("tries on the one pointed at without keeping it, and puts the kept one back when the pointer moves away", async () => {
    const { bridge, window, user } = await onAppearance((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    await waitFor(() => expect(onThePage()).toBe("Sunset"));

    await user.hover(await tile(window, "Forest"));
    expect(onThePage()).toBe("Forest");
    expect(await kept(window)).toBe("Sunset");

    await user.hover(await tile(window, "SAW"));
    expect(stylesheetOnThePage()).toBeNull();

    await user.unhover(await tile(window, "SAW"));
    expect(onThePage()).toBe("Sunset");
    expect(bridge.settingColourThemeCalls).toEqual([]);
  });

  it("is reached by Tab on the kept one, tries each on as the arrows pass it, keeps with Return, and puts the kept one back on Tab away", async () => {
    const { bridge, window, user } = await onAppearance((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    const sunsetTile = await tile(window, "Sunset");
    within(window).getByRole("button", { name: "Dark" }).focus();

    await user.tab();
    expect(document.activeElement).toBe(sunsetTile);
    expect(onThePage()).toBe("Sunset");

    await user.keyboard("{ArrowRight}");
    expect(document.activeElement).toBe(await tile(window, "Tape"));
    expect(onThePage()).toBe("Tape");

    await user.keyboard("{ArrowDown}");
    expect(onThePage()).toBe("Rose");
    expect(bridge.settingColourThemeCalls).toEqual([]);

    await user.keyboard("{Enter}");
    expect(bridge.settingColourThemeCalls).toEqual(["Rose"]);
    expect(await kept(window)).toBe("Rose");

    await user.keyboard("{Home}");
    expect(stylesheetOnThePage()).toBeNull();

    await user.tab();
    expect(window.contains(document.activeElement)).toBe(true);
    expect((await gallery(window)).contains(document.activeElement)).toBe(false);
    expect(onThePage()).toBe("Rose");
    expect(bridge.settingColourThemeCalls).toEqual(["Rose"]);
  });

  it("puts the kept one back when Settings closes while one is tried on", async () => {
    const { window, user } = await onAppearance((bridge) => {
      bridge.keptColourTheme = "Sunset";
    });
    await user.hover(await tile(window, "Forest"));
    expect(onThePage()).toBe("Forest");

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
    expect(onThePage()).toBe("Sunset");
  });

  it("names the one shown under the gallery, says what it is, and says in words what SAW turned on this side", async () => {
    const { window, user } = await onAppearance();
    await gallery(window);
    expect(shownLine(window)).toBe("SAW. As SAW looks today, unchanged.");

    await user.hover(await tile(window, "Midnight"));
    await waitFor(() => expect(shownLine(window)).toBe("Midnight. Deep blue-black, violet."));

    await user.hover(await tile(window, "Forest"));
    await waitFor(() =>
      expect(shownLine(window)).toBe(
        "Forest. Dark green, lime. In Dark, SAW turned Forest's accent 20° round the colour wheel, so that every colour that carries a meaning can still be seen and told apart.",
      ),
    );
  });

  it("draws each picture in its own theme's colours, so the pictures stay as they are while one is tried on", async () => {
    const { window, user } = await onAppearance();
    const sunsetTile = await tile(window, "Sunset");
    const accent = coloursOf(sunset, "dark").tokens["--accent"];

    await waitFor(() => expect(sunsetTile.querySelector<HTMLElement>(".colour-theme-picture")?.style.getPropertyValue("--accent")).toBe(accent));
    expect((await tile(window, "SAW")).querySelector(".colour-theme-picture")?.classList.contains("saws-own-colours")).toBe(true);

    await user.hover(await tile(window, "Forest"));

    expect(sunsetTile.querySelector<HTMLElement>(".colour-theme-picture")?.style.getPropertyValue("--accent")).toBe(accent);
  });

  it("shows a colour theme kept elsewhere", async () => {
    const { bridge, window } = await onAppearance();
    await gallery(window);

    await act(() => bridge.setColourTheme("Ocean"));

    expect(await kept(window)).toBe("Ocean");
  });

  it("marks SAW for a kept name this SAW does not know", async () => {
    const { window } = await onAppearance((bridge) => {
      bridge.keptColourTheme = "A theme a newer SAW made";
    });

    expect(await kept(window)).toBe("SAW");
  });

  it("says why a colour theme could not be kept and keeps the one before", async () => {
    const { window, user } = await onAppearance((bridge) => {
      bridge.colourThemeRefusal = "SAW could not keep this setting for the next launch: disk full";
    });

    await user.click(await tile(window, "Sunset"));

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep this setting for the next launch: disk full");
    expect(await kept(window)).toBe("SAW");

    await user.unhover(await tile(window, "Sunset"));
    await user.tab();

    expect(onThePage()).toBe("SAW");
  });
});
