import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type { NamedProject, ProjectView } from "./bridge";
import { ANOTHER_SAVE_UNDER_WAY } from "./leaving";
import { createFakeBridge, fakeLayoutOf, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, onLow, project } from "./testing/rollFixture";
import { rule } from "./testing/themeRules";
import { createScriptedProvider, says } from "./testing/scriptedProvider";
import { answerUnsavedPrompt, unsavedPrompt } from "./testing/unsavedPrompt";
import { shownName, untilShownAsEdited } from "./testing/projectTitle";
import { STILL_OPENING_AFTER_MS } from "./useOpeningScreen";

type Fake = ReturnType<typeof createFakeBridge>;

afterEach(() => {
  vi.useRealTimers();
  cleanup();
});

const OPEN = "{Meta>}o{/Meta}";
const dembow: NamedProject = { name: "dembow", project };
const STILL = "Still starting a plugin. If it showed a window of its own, such as an update prompt, it may be waiting for your answer there.";
const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const cover = () => document.querySelector(".opening-screen");
const loadingWords = () => cover()?.querySelector("[role=status]")?.textContent ?? null;
const behindTheCover = () => document.querySelector("main")?.hasAttribute("inert");
const pluginsBar = () => screen.queryByRole("progressbar", { name: "Plugins started" });

async function openingDembow(leaving: ProjectView = project) {
  const bridge = createFakeBridge(leaving);
  bridge.pickedInOpenPanel = dembow;
  bridge.holdOpen = true;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  const user = userEvent.setup({ delay: null });
  await user.keyboard(OPEN);
  await waitFor(() => expect(bridge.openCalls).toBe(1));
  return { bridge, user };
}

describe("opening a project whose plugins take a while", () => {
  it("keeps showing the project while Open's panel is up", async () => {
    await openingDembow();

    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
  });

  it("covers the project with a loading screen once the folder is chosen: its name, a spinner and the words", async () => {
    const { bridge } = await openingDembow();

    act(() => bridge.tellOpening({ name: "dembow", started: 0, of: 0 }));

    expect(screen.getByRole("heading", { name: "dembow" })).toBeTruthy();
    expect(screen.getByRole("progressbar", { name: "Opening" })).toBeTruthy();
    expect(loadingWords()).toBe("Opening “dembow”…");
    expect(behindTheCover()).toBe(true);
    expect(notice()).toBeNull();
  });

  it("fills the bar with the plugins started out of all", async () => {
    const { bridge } = await openingDembow();

    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));

    expect([pluginsBar()?.getAttribute("value"), pluginsBar()?.getAttribute("max")]).toEqual(["3", "10"]);
    expect(loadingWords()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
  });

  it("leaves keys alone while the loading screen is up, so nothing plays or changes behind it", async () => {
    const { bridge, user } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    const playsBefore = bridge.toggleCalls;

    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(playsBefore);
  });

  it("says a plugin may be waiting on a window of its own when nothing has started for a while", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { bridge } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));

    await act(async () => vi.advanceTimersByTime(STILL_OPENING_AFTER_MS - 100));
    expect(loadingWords()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
    act(() => bridge.tellOpening({ name: "dembow", started: 4, of: 10 }));
    await act(async () => vi.advanceTimersByTime(STILL_OPENING_AFTER_MS - 100));
    expect(loadingWords()).toBe("Opening “dembow”… starting plugins, 4 of 10.");
    await act(async () => vi.advanceTimersByTime(100));
    expect(loadingWords()).toBe(`Opening “dembow”… starting plugins, 4 of 10. ${STILL}`);
  });

  it("does nothing on a second open while the first is still opening", async () => {
    const { bridge, user } = await openingDembow();

    await user.keyboard(OPEN);
    await act(async () => {});

    expect(bridge.openCalls).toBe(1);
  });

  it("does nothing on a second open while the first is still opening, though the project left had unsaved changes", async () => {
    const bridge = createFakeBridge(project);
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider(says("Two notes."))} />);
    const user = userEvent.setup({ delay: null });
    await click(screen.getByLabelText("Piano roll"), onLow);
    await user.type(screen.getByLabelText("Ask Claude"), "what is here?{Enter}");
    await screen.findByText("Two notes.");
    await untilShownAsEdited();
    bridge.pickedInOpenPanel = dembow;
    bridge.holdOpen = true;
    await user.keyboard(OPEN);
    await answerUnsavedPrompt(user, "Don't Save");
    await waitFor(() => expect(bridge.openCalls).toBe(1));

    await user.keyboard(OPEN);
    await act(async () => {});

    expect(unsavedPrompt()).toBeNull();
    expect(bridge.openCalls).toBe(1);
  });

  it("gives way to the opened project, with its own notice or none", async () => {
    const { bridge } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 10, of: 10 }));

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(shownName()).toBe("dembow"));
    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
    expect(notice()).toBeNull();
  });

  it("stops counting once the project is open", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { bridge } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    await act(async () => bridge.finishOpen());
    await waitFor(() => expect(shownName()).toBe("dembow"));

    act(() => bridge.tellOpening({ name: "dembow", started: 4, of: 10 }));
    await act(async () => vi.advanceTimersByTime(STILL_OPENING_AFTER_MS));

    expect(cover()).toBeNull();
    expect(notice()).toBeNull();
  });

  it("goes back to the project it showed, saying so, when opening fails", async () => {
    const { bridge } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    bridge.refuseOpen = "Could not open “dembow”: it is not a project";

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(notice()).toBe("Could not open “dembow”: it is not a project"));
    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
    expect(shownName()).toBe("Untitled");
  });

  it("puts the keyboard back where it was when the open fails", async () => {
    const bridge = createFakeBridge(project);
    bridge.pickedInOpenPanel = dembow;
    bridge.holdOpen = true;
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup({ delay: null });
    const askBox = screen.getByLabelText("Ask Claude");
    await user.click(askBox);
    await user.keyboard(OPEN);
    await waitFor(() => expect(bridge.openCalls).toBe(1));
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    bridge.refuseOpen = "Could not open “dembow”: it is not a project";

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(cover()).toBeNull());
    expect(document.activeElement).toBe(askBox);
  });

  it("shows no loading screen when Open's panel is cancelled", async () => {
    const bridge = createFakeBridge(project);
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup({ delay: null });

    await user.keyboard(OPEN);
    await waitFor(() => expect(bridge.openCalls).toBe(1));
    await act(async () => {});

    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
  });
});

describe("the native menus under the loading screen", () => {
  const twoTracks: ProjectView = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };
  async function underTheLoadingScreen() {
    const opening = await openingDembow(twoTracks);
    act(() => opening.bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    return opening;
  }
  const dialogNamed = (name: string) => screen.queryByRole("dialog", { name });

  it.each([
    ["SAW ▸ Settings…", "Settings", (bridge: Fake) => bridge.chooseSettingsFromMenu()],
    ["SAW ▸ About SAW", "About SAW", (bridge: Fake) => bridge.chooseAboutFromMenu()],
    ["View ▸ Customize Toolbar…", "Customize Toolbar", (bridge: Fake) => bridge.chooseCustomizeToolbarFromMenu()],
  ])("opens no sheet from %s, not even once the project opens", async (_item, sheet, choose) => {
    const { bridge } = await underTheLoadingScreen();

    act(() => choose(bridge));
    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(cover()).toBeNull());
    expect(dialogNamed(sheet)).toBeNull();
  });

  it("adds, copies and deletes no track from the Track menu", async () => {
    const { bridge } = await underTheLoadingScreen();
    const commandsBefore = bridge.commands.length;

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "newTrack", sound: "synth" }));
    await act(async () => bridge.chooseFromTheTrackMenu({ type: "newBus" }));
    await act(async () => bridge.chooseFromTheTrackMenu({ type: "duplicate" }));
    await act(async () => bridge.chooseFromTheTrackMenu({ type: "delete" }));

    expect(bridge.addTrackCalls).toBe(0);
    expect(bridge.duplicateCalls).toEqual([]);
    expect(bridge.commands.slice(commandsBefore)).toEqual([]);
  });

  it("flips no track switch from the Track menu, and sends its tick back as the track has it", async () => {
    const { bridge } = await underTheLoadingScreen();
    const looksBefore = bridge.trackMenuLooks.length;

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "shownOnOthers" }));

    expect(bridge.trackSettingCalls).toEqual([]);
    await waitFor(() => expect(bridge.trackMenuLooks.length).toBeGreaterThan(looksBefore));
    expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ shownOnOthers: { ticked: true } });
  });

  it("changes no track heads from View ▸ Track Heads, and sends the tick back as the project has it", async () => {
    const { bridge } = await underTheLoadingScreen();
    const tickedBefore = bridge.ticked.length;

    await act(async () => bridge.chooseTrackHeadFromMenu("pan"));

    expect(bridge.settingTrackHeadsCalls).toEqual([]);
    await waitFor(() => expect(bridge.ticked.slice(tickedBefore)).toEqual([project.trackHeads]));
  });

  it("updates no saved layout from View ▸ Layouts ▸ Update Layout with the window it covers", async () => {
    const { bridge } = await underTheLoadingScreen();
    const kept = [{ name: "Mixing", layout: fakeLayoutOf({ ...twoTracks, othersShown: true }) }];
    bridge.savedLayouts = kept;

    await act(async () => bridge.chooseLayoutFromMenu({ type: "update", name: "Mixing" }));

    expect(bridge.savedLayouts).toBe(kept);
  });

  it("names the window after the project opening, not the one it covers", async () => {
    const { bridge } = await underTheLoadingScreen();

    await waitFor(() => expect(bridge.titles.at(-1)).toBe("dembow"));
    expect(document.title).toBe("dembow");
  });
});

describe("what Open tells the core about the project it leaves", () => {
  async function editedThenOpening(answer: "Save" | "Don't Save") {
    const bridge = createFakeBridge({ ...project, unsaved: true });
    bridge.pickedInOpenPanel = dembow;
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup({ delay: null });
    await user.keyboard(OPEN);
    await answerUnsavedPrompt(user, answer);
    await waitFor(() => expect(bridge.openCalls).toBe(1));
    return bridge;
  }

  it("says unsaved work was let go when the user chose Don't Save", async () => {
    const bridge = await editedThenOpening("Don't Save");

    expect(bridge.opensLettingUnsavedGo).toEqual([true]);
  });

  it("says none was let go when the user saved first", async () => {
    const bridge = await editedThenOpening("Save");

    expect(bridge.opensLettingUnsavedGo).toEqual([false]);
  });

  it("says none was let go when nothing was unsaved", async () => {
    const { bridge } = await openingDembow();

    expect(bridge.opensLettingUnsavedGo).toEqual([false]);
  });
});

describe("a quit the core asks about under the loading screen", () => {
  const stackedAt = (selector: string) => Number(/z-index:\s*(\d+);/.exec(rule(selector))?.[1]);
  const promptsQuestion = () => unsavedPrompt()?.querySelector("strong")?.textContent ?? null;
  const promptsError = () => unsavedPrompt()?.querySelector("[role=alert]")?.textContent ?? null;

  async function askedUnderTheLoadingScreen() {
    const opening = await openingDembow();
    act(() => opening.bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    await act(async () => opening.bridge.requestQuit());
    return opening;
  }

  it("shows its prompt over the loading screen, where it can be answered, and tells the shell once it is drawn", async () => {
    const { bridge } = await askedUnderTheLoadingScreen();

    const prompt = unsavedPrompt()!;
    expect(prompt.closest("[inert]")).toBeNull();
    expect(cover()!.compareDocumentPosition(prompt) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect([...prompt.parentElement!.classList]).toEqual(["dialog-backdrop", "asked-on-top"]);
    expect(stackedAt(".dialog-backdrop.asked-on-top")).toBeGreaterThan(stackedAt(".opening-screen"));
    await waitFor(() => expect(bridge.quitPromptShownCalls).toBe(1));
  });

  it("names the project opening, which is the one the core holds for most of the wait", async () => {
    await askedUnderTheLoadingScreen();

    expect(promptsQuestion()).toBe("Save changes to “dembow”?");
  });

  it("quits on Don't Save", async () => {
    const { bridge, user } = await askedUnderTheLoadingScreen();

    await answerUnsavedPrompt(user, "Don't Save");

    await waitFor(() => expect(bridge.quitCalls).toBe(1));
  });

  it.each([
    ["Cancel", (user: ReturnType<typeof userEvent.setup>) => answerUnsavedPrompt(user, "Cancel")],
    ["Escape", (user: ReturnType<typeof userEvent.setup>) => user.keyboard("{Escape}")],
  ])("calls the quit off on %s and goes on opening", async (_answer, give) => {
    const { bridge, user } = await askedUnderTheLoadingScreen();

    await give(user);

    await waitFor(() => expect(bridge.callOffQuitCalls).toBe(1));
    expect(unsavedPrompt()).toBeNull();
    expect(bridge.quitCalls).toBe(0);
    expect(loadingWords()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
  });

  it("keeps every other key from the project behind, as the loading screen does", async () => {
    const { bridge, user } = await askedUnderTheLoadingScreen();
    const playsBefore = bridge.toggleCalls;
    act(() => (document.activeElement as HTMLElement | null)?.blur());

    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(playsBefore);
    expect(unsavedPrompt()).not.toBeNull();
  });

  it("says on Save that the open has not finished, saving nothing, and stays up", async () => {
    const { bridge, user } = await askedUnderTheLoadingScreen();

    await answerUnsavedPrompt(user, "Save");

    expect(promptsError()).toBe(ANOTHER_SAVE_UNDER_WAY);
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.quitCalls).toBe(0);
  });

  it("stays up once the project is open, still naming it", async () => {
    const { bridge } = await askedUnderTheLoadingScreen();

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(cover()).toBeNull());
    expect(promptsQuestion()).toBe("Save changes to “dembow”?");
    expect(behindTheCover()).toBe(false);
  });

  it("names the project still open, and saves it, once the open it interrupted asks first", async () => {
    const { bridge, user } = await askedUnderTheLoadingScreen();
    bridge.changedLateSoAskFirst = [{ ...project, tempoBpm: 133, unsaved: true }];

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(cover()).toBeNull());
    expect(promptsQuestion()).toBe("Save changes to “Untitled”?");
    await answerUnsavedPrompt(user, "Save");
    await waitFor(() => expect(bridge.quitCalls).toBe(1));
    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.chosenOpensLettingUnsavedGo).toEqual([]);
  });

  async function askedWithTheAskBoxFocused() {
    const bridge = createFakeBridge(project);
    bridge.pickedInOpenPanel = dembow;
    bridge.holdOpen = true;
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    const user = userEvent.setup({ delay: null });
    const askBox = screen.getByLabelText("Ask Claude");
    await user.click(askBox);
    await user.keyboard(OPEN);
    await waitFor(() => expect(bridge.openCalls).toBe(1));
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    await act(async () => bridge.requestQuit());
    return { bridge, user, askBox };
  }

  it("puts the keyboard back where it was when the open fails, though the quit was called off under the loading screen", async () => {
    const { bridge, user, askBox } = await askedWithTheAskBoxFocused();
    await answerUnsavedPrompt(user, "Cancel");
    act(() => (document.activeElement as HTMLElement | null)?.blur());
    bridge.refuseOpen = "Could not open “dembow”: it is not a project";

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(cover()).toBeNull());
    expect(document.activeElement).toBe(askBox);
  });

  it("leaves the keyboard in the prompt when the project opens with the prompt still up", async () => {
    const { bridge } = await askedWithTheAskBoxFocused();
    const inThePrompt = document.activeElement;
    expect(unsavedPrompt()!.contains(inThePrompt)).toBe(true);

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(cover()).toBeNull());
    expect(document.activeElement).toBe(inThePrompt);
  });

  it("shows its prompt over the blank screen at launch too, naming the project the window holds", async () => {
    const bridge = await launchingWithDembowLast();

    await act(async () => bridge.requestQuit());

    expect(unsavedPrompt()!.closest("[inert]")).toBeNull();
    expect(promptsQuestion()).toBe("Save changes to “Untitled”?");
  });
});

const SETTINGS_SET_ASIDE = "SAW could not read its settings, so it started with the defaults. The old settings file is kept at /config/settings.damaged-2026-12-28.json.";

async function launchingWithDembowLast() {
  const bridge = createFakeBridge(project);
  bridge.lastProject = dembow;
  bridge.holdReopen = true;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  await waitFor(() => expect(bridge.reopenCalls).toBe(1));
  return bridge;
}

describe("reopening the last project at launch", () => {
  it("never shows the Untitled project while it waits to hear what reopens", async () => {
    await launchingWithDembowLast();

    expect(cover()?.textContent).toBe("");
    expect(behindTheCover()).toBe(true);
  });

  it("shows the loading screen with Open's words once the core says it is opening", async () => {
    const bridge = await launchingWithDembowLast();

    act(() => bridge.tellOpening({ name: "dembow", started: 0, of: 0 }));

    expect(screen.getByRole("heading", { name: "dembow" })).toBeTruthy();
    expect(loadingWords()).toBe("Opening “dembow”…");
  });

  it("fills the bar with the plugins started out of all", async () => {
    const bridge = await launchingWithDembowLast();

    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));

    expect(pluginsBar()?.getAttribute("value")).toBe("3");
    expect(loadingWords()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
  });

  it("goes back to a new project, saying why, when the last one cannot be reopened", async () => {
    const bridge = await launchingWithDembowLast();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    bridge.notReopened = "Could not reopen “dembow”: it is no longer there. A new project was started instead.";

    await act(async () => bridge.finishReopen());

    await waitFor(() => expect(notice()).toBe("Could not reopen “dembow”: it is no longer there. A new project was started instead."));
    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
  });

  it("says once, after the reopened project's own notice, that the settings were set aside", async () => {
    const bridge = await launchingWithDembowLast();
    bridge.noticeOnReopen = "The audio clip “Vox” is silent.";
    bridge.settingsSetAside = SETTINGS_SET_ASIDE;

    await act(async () => bridge.finishReopen());

    await waitFor(() => expect(notice()).toBe(`The audio clip “Vox” is silent. ${SETTINGS_SET_ASIDE}`));
    expect(bridge.settingsSetAside).toBeNull();
  });

  it("says that the settings were set aside when no project reopens", async () => {
    const bridge = createFakeBridge(project);
    bridge.settingsSetAside = SETTINGS_SET_ASIDE;

    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    await waitFor(() => expect(notice()).toBe(SETTINGS_SET_ASIDE));
  });

  it("says that the settings were set aside even when the project at launch cannot be shown", async () => {
    const bridge = createFakeBridge(project);
    bridge.settingsSetAside = SETTINGS_SET_ASIDE;
    bridge.getProject = () => Promise.reject(new Error("no engine"));
    vi.spyOn(console, "error").mockImplementation(() => {});

    await act(async () => {
      render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    });

    await waitFor(() => expect(notice()).toBe(SETTINGS_SET_ASIDE));
    vi.restoreAllMocks();
  });

  it("says that the settings were set aside after saying why the last project cannot be reopened", async () => {
    const bridge = await launchingWithDembowLast();
    bridge.notReopened = "Could not reopen “dembow”: it is no longer there. A new project was started instead.";
    bridge.settingsSetAside = SETTINGS_SET_ASIDE;
    await act(async () => bridge.finishReopen());

    await waitFor(() => expect(notice()).toBe(`Could not reopen “dembow”: it is no longer there. A new project was started instead. ${SETTINGS_SET_ASIDE}`));
  });

  it("gives way to the reopened project, with its own notice", async () => {
    const bridge = await launchingWithDembowLast();
    bridge.noticeOnReopen = "The audio clip “Vox” is silent.";
    act(() => bridge.tellOpening({ name: "dembow", started: 10, of: 10 }));

    await act(async () => bridge.finishReopen());

    await waitFor(() => expect(shownName()).toBe("dembow"));
    expect(notice()).toBe("The audio clip “Vox” is silent.");
  });

  it("leaves the File menu alone under the blank cover, so the reopen still comes and ends it", async () => {
    const bridge = createFakeBridge(project);
    bridge.lastProject = dembow;
    const launched = bridge.getProject.bind(bridge);
    let answer = () => {};
    bridge.getProject = () => new Promise((given) => (answer = () => given(launched())));
    await act(async () => {
      render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    });

    await act(async () => bridge.chooseFromFileMenu("saveAs"));
    await act(async () => answer());

    expect(bridge.saveCalls).toEqual([]);
    await waitFor(() => expect(shownName()).toBe("dembow"));
    expect(cover()).toBeNull();
  });

  it("does nothing on Open while the last project is still reopening", async () => {
    const bridge = await launchingWithDembowLast();
    bridge.pickedInOpenPanel = dembow;
    const user = userEvent.setup({ delay: null });

    await user.keyboard(OPEN);
    await act(async () => {});

    expect(bridge.openCalls).toBe(0);
  });

  it("shows the project behind, not a blank window, when the page cannot get the project at launch", async () => {
    const bridge = createFakeBridge(project);
    bridge.getProject = () => Promise.reject(new Error("no core"));
    const quiet = vi.spyOn(console, "error").mockImplementation(() => {});

    await act(async () => {
      render(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    });

    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
    quiet.mockRestore();
  });

  it("starts as it is, saying nothing, when there is no last project", async () => {
    const bridge = createFakeBridge(project);

    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    await waitFor(() => expect(bridge.reopenCalls).toBe(1));
    expect(notice()).toBeNull();
    expect(cover()).toBeNull();
    expect(behindTheCover()).toBe(false);
  });
});

describe("a never-saved song's safety copy, brought back at launch", () => {
  it("opens untitled and marked unsaved, with its conversation", async () => {
    const bridge = createFakeBridge(project);
    bridge.broughtBackAtLaunch = {
      project: { ...project, unsaved: true },
      conversation: [{ from: "user", text: "make the bass line busier" }],
    };

    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    await waitFor(() => expect(bridge.reopenCalls).toBe(1));
    await untilShownAsEdited();
    expect(shownName()).toBe("Untitled");
    expect(await screen.findByText("make the bass line busier")).toBeTruthy();
  });
});
