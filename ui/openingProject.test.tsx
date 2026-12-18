import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type { NamedProject } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { click, onLow, project } from "./testing/rollFixture";
import { createScriptedProvider, says } from "./testing/scriptedProvider";
import { answerUnsavedPrompt, unsavedPrompt } from "./testing/unsavedPrompt";
import { shownName, untilShownAsEdited } from "./testing/projectTitle";
import { STILL_OPENING_AFTER_MS } from "./useOpeningScreen";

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

async function openingDembow() {
  const bridge = createFakeBridge(project);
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
