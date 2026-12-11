import { act, cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { shownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";
import { unsavedPrompt } from "./testing/unsavedPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const DLS = "au:aumu:dls :appl";
const NEW = "{Meta>}n{/Meta}";

const playingAPlugin: ProjectView = {
  ...project,
  tracks: project.tracks.map((track, index) => (index === 0 ? { ...track, plugin: DLS } : track)),
};
const pluginTrack = playingAPlugin.tracks[0];
const editedInItsWindow: ProjectView = { ...playingAPlugin, unsaved: true };

const withSoundMenus: ProjectView = { ...playingAPlugin, soundMenus: true };

async function renderApp(open: ProjectView = withSoundMenus) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider();
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, user: userEvent.setup() };
}

const openPlugin = () => screen.getByRole("button", { name: `${pluginTrack.name}: open plugin` });
const newDialog = () => screen.queryByRole("dialog", { name: "New project" });

describe("a plugin's window", () => {
  it("opens from its track's row", async () => {
    const { bridge, user } = await renderApp();

    await user.click(openPlugin());

    expect(bridge.openPluginWindowCalls).toEqual([pluginTrack.id]);
  });

  it("opens from the plugin's name on its track's row, while the sound menus are hidden", async () => {
    const { bridge, user } = await renderApp(playingAPlugin);

    await user.click(screen.getByRole("button", { name: `${pluginTrack.name}: open plugin ${DLS}` }));

    expect(bridge.openPluginWindowCalls).toEqual([pluginTrack.id]);
  });

  it("says why when it cannot open", async () => {
    const { bridge, user } = await renderApp();
    bridge.openPluginWindow = async () => {
      throw "The plugin's window could not open: this Audio Unit offers no window";
    };

    await user.click(openPlugin());

    expect(await screen.findByRole("alert")).toHaveProperty("textContent", "The plugin's window could not open: this Audio Unit offers no window");
  });

  it("marks the project edited when a change made there arrives", async () => {
    const { bridge } = await renderApp();
    expect(shownAsEdited()).toBe(false);

    act(() => bridge.editInPlugin(editedInItsWindow));

    expect(shownAsEdited()).toBe(true);
  });
});

describe("leaving a project that plays a plugin", () => {
  it("counts a change in the plugin's window not yet arrived, and asks to save it", async () => {
    const { bridge, user } = await renderApp();
    bridge.settledProject = editedInItsWindow;

    await user.keyboard(NEW);

    await waitFor(() => expect(unsavedPrompt()).not.toBeNull());
    expect(bridge.settleBeforeLeavingCalls).toBe(1);
    await waitFor(() => expect(shownAsEdited()).toBe(true));
    expect(newDialog()).toBeNull();
  });

  it("goes ahead without asking when the plugins changed nothing", async () => {
    const { bridge, user } = await renderApp();

    await user.keyboard(NEW);

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(bridge.settleBeforeLeavingCalls).toBe(1);
    expect(unsavedPrompt()).toBeNull();
  });

  it("asks to save the edits already shown when the plugins cannot be settled", async () => {
    const { bridge, user } = await renderApp(editedInItsWindow);
    bridge.settleBeforeLeaving = async () => {
      throw "the helper has gone";
    };

    await user.keyboard(NEW);

    await waitFor(() => expect(unsavedPrompt()).not.toBeNull());
    expect(newDialog()).toBeNull();
  });

  it("goes ahead when the plugins cannot be settled and nothing was edited", async () => {
    const { bridge, user } = await renderApp();
    bridge.settleBeforeLeaving = async () => {
      throw "the helper has gone";
    };

    await user.keyboard(NEW);

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(unsavedPrompt()).toBeNull();
  });

  it("is not held up when no track plays a plugin", async () => {
    const { bridge, user } = await renderApp(project);

    await user.keyboard(NEW);

    await waitFor(() => expect(newDialog()).not.toBeNull());
    expect(bridge.settleBeforeLeavingCalls).toBe(0);
  });
});
