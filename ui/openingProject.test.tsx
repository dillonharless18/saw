import { act, cleanup, screen, waitFor } from "@testing-library/react";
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
  it("says it is opening once the folder is chosen, out loud as an alert", async () => {
    const { bridge } = await openingDembow();

    act(() => bridge.tellOpening({ name: "dembow", started: 0, of: 0 }));

    expect(screen.getByRole("alert").textContent).toBe("Opening “dembow”…");
  });

  it("counts the plugins as they start", async () => {
    const { bridge } = await openingDembow();

    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));

    expect(notice()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
  });

  it("says a plugin may be waiting on a window of its own when nothing has started for a while", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { bridge } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));

    await act(async () => vi.advanceTimersByTime(STILL_OPENING_AFTER_MS - 100));
    expect(notice()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
    act(() => bridge.tellOpening({ name: "dembow", started: 4, of: 10 }));
    await act(async () => vi.advanceTimersByTime(STILL_OPENING_AFTER_MS - 100));
    expect(notice()).toBe("Opening “dembow”… starting plugins, 4 of 10.");
    await act(async () => vi.advanceTimersByTime(100));
    expect(notice()).toBe(`Opening “dembow”… starting plugins, 4 of 10. ${STILL}`);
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

    expect(notice()).toBeNull();
  });

  it("says so when opening fails", async () => {
    const { bridge } = await openingDembow();
    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));
    bridge.refuseOpen = "Could not open “dembow”: it is not a project";

    await act(async () => bridge.finishOpen());

    await waitFor(() => expect(notice()).toBe("Could not open “dembow”: it is not a project"));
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
  it("asks for it once the page is up, and says it is opening with Open's words", async () => {
    const bridge = await launchingWithDembowLast();

    act(() => bridge.tellOpening({ name: "dembow", started: 0, of: 0 }));

    expect(notice()).toBe("Opening “dembow”…");
  });

  it("counts the plugins as they start", async () => {
    const bridge = await launchingWithDembowLast();

    act(() => bridge.tellOpening({ name: "dembow", started: 3, of: 10 }));

    expect(notice()).toBe("Opening “dembow”… starting plugins, 3 of 10.");
  });

  it("gives way to the reopened project, with its own notice", async () => {
    const bridge = await launchingWithDembowLast();
    bridge.noticeOnReopen = "The audio clip “Vox” is silent.";
    act(() => bridge.tellOpening({ name: "dembow", started: 10, of: 10 }));

    await act(async () => bridge.finishReopen());

    await waitFor(() => expect(shownName()).toBe("dembow"));
    expect(notice()).toBe("The audio clip “Vox” is silent.");
  });

  it("does nothing on Open while the last project is still reopening", async () => {
    const bridge = await launchingWithDembowLast();
    bridge.pickedInOpenPanel = dembow;
    const user = userEvent.setup({ delay: null });

    await user.keyboard(OPEN);
    await act(async () => {});

    expect(bridge.openCalls).toBe(0);
  });

  it("starts as it is, saying nothing, when there is no last project", async () => {
    const bridge = createFakeBridge(project);

    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);

    await waitFor(() => expect(bridge.reopenCalls).toBe(1));
    expect(notice()).toBeNull();
  });
});
