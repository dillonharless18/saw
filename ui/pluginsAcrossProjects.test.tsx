import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { asksFirst, type FoundEffect, type PluginNotRunning, type PluginsView, type ProjectView, type TrackView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { shownName } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const LOWPASS: FoundEffect = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false };
const DELAY: FoundEffect = { id: "au:aufx:dely:appl", name: "AUDelay", maker: "Apple", kind: "Delay", drawn: false };
const NOT_INSTALLED = "au:aufx:vrb1:none";
const DLS = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const CHOIR = "au:aumu:choi:none";
const SLOT = 12;
const OPEN = "{Meta>}o{/Meta}";
const track = project.tracks[0];
const found: PluginsView = { scanning: false, found: [DLS], effects: [LOWPASS, DELAY], notRunning: [] };

const withTrack = (changed: Partial<TrackView>): ProjectView => ({
  ...project,
  soundMenus: true,
  tracks: project.tracks.map((each, index) => (index === 0 ? { ...each, ...changed } : each)),
});
const through = (effect: string) => withTrack({ effects: [effect], effectsOn: [true], effectSlots: [SLOT] });

const missingInItsSlot: PluginNotRunning = { of: { strip: "track", track: track.id }, effect: 0, slot: SLOT, state: "missing" };
const missingByPlace: PluginNotRunning = { of: { strip: "track", track: track.id }, state: "missing" };
const missing = (notRunning: PluginNotRunning): PluginsView => ({ ...found, notRunning: [notRunning] });

const effectStatus = (effect: string) => screen.queryByRole("status", { name: `${track.name}: effect 1, ${effect}, missing` });
const effectsList = () => screen.queryByRole("list", { name: `${track.name}: effects` });
const shownEffect = (effect: string) => (effectsList() === null ? null : within(effectsList()!).queryByText(effect));
const instrumentStatus = () => screen.queryByRole("status", { name: `${track.name}: plugin missing` });

const LEFT = through(NOT_INSTALLED);
const OPENED = through(LOWPASS.id);
const LOWPASS_SHOWN = "AULowpass (Apple)";

async function launched(leaving: ProjectView, plugins: PluginsView) {
  const bridge = createFakeBridge(leaving);
  bridge.pluginsView = plugins;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return { bridge, user: userEvent.setup() };
}

const opening = (bridge: Fake, opened: ProjectView) => {
  bridge.pickedInOpenPanel = { name: "dembow", project: opened };
};

async function shownOpened() {
  await waitFor(() => expect(shownEffect(LOWPASS_SHOWN)).not.toBeNull());
}

type Launched = Awaited<ReturnType<typeof launched>>;

async function newWith({ bridge, user }: Launched, made: ProjectView, ofTheNew: PluginsView) {
  const making = bridge.newProject.bind(bridge);
  bridge.newProject = async (meter) => {
    const answer = await making(meter);
    return asksFirst(answer) ? answer : { ...answer, project: { ...answer.project, tracks: made.tracks } };
  };
  bridge.pluginsView = ofTheNew;
  await user.keyboard("{Meta>}n{/Meta}");
  await user.click(within(await screen.findByRole("dialog", { name: "New project" })).getByRole("button", { name: "Create" }));
}

async function revertedTo({ bridge }: Launched, backup: ProjectView, ofTheBackup: PluginsView) {
  bridge.savedAs = "My Song";
  bridge.backupsKept["a backup"] = { project: backup, conversation: [] };
  bridge.pluginsView = ofTheBackup;
  await act(async () => bridge.chooseRevertToFromMenu("a backup"));
}

async function launchingToReopen(atLaunch: ProjectView, ofTheLaunched: PluginsView, last: ProjectView) {
  const bridge = createFakeBridge(atLaunch);
  bridge.pluginsView = ofTheLaunched;
  bridge.lastProject = { name: "dembow", project: last };
  bridge.holdReopen = true;
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  await waitFor(() => expect(bridge.reopenCalls).toBe(1));
  return bridge;
}

async function opened(leaving: ProjectView, left: PluginsView, openedProject: ProjectView, ofTheOpened: PluginsView) {
  const app = await launched(leaving, left);
  opening(app.bridge, openedProject);
  app.bridge.pluginsView = ofTheOpened;
  await app.user.keyboard(OPEN);
  return app;
}

describe("the project just left greys nothing on the one now shown", () => {
  it("after Open, an effect missing in the old project greys no effect of the new one in the same slot", async () => {
    const { bridge, user } = await launched(LEFT, missing(missingInItsSlot));
    expect(effectStatus(NOT_INSTALLED)).not.toBeNull();
    opening(bridge, OPENED);
    bridge.pluginsGate = new Promise(() => {});
    bridge.pluginsView = found;

    await user.keyboard(OPEN);

    await shownOpened();
    expect(effectStatus(LOWPASS_SHOWN)).toBeNull();
  });

  it("after Open, an instrument missing in the old project greys nothing on the new one's track of the same id", async () => {
    const app = await launched(withTrack({ plugin: CHOIR }), missing(missingByPlace));
    expect(instrumentStatus()).not.toBeNull();
    opening(app.bridge, withTrack({ plugin: DLS.id, name: track.name }));
    app.bridge.pluginsGate = new Promise(() => {});
    app.bridge.pluginsView = found;

    await app.user.keyboard(OPEN);

    await waitFor(() => expect(app.bridge.pluginsProject).toBe(1));
    await waitFor(() => expect(screen.queryByRole("button", { name: `${track.name}: open plugin` })).not.toBeNull());
    expect(instrumentStatus()).toBeNull();
  });

  it("after New, the old project's missing effect greys no effect of the new one", async () => {
    const app = await launched(LEFT, missing(missingInItsSlot));
    app.bridge.pluginsGate = new Promise(() => {});

    await newWith(app, OPENED, found);

    await shownOpened();
    expect(effectStatus(LOWPASS_SHOWN)).toBeNull();
  });

  it("after Revert, the song's missing effect greys no effect of the backup in the same slot", async () => {
    const app = await launched(LEFT, missing(missingInItsSlot));
    app.bridge.pluginsGate = new Promise(() => {});

    await revertedTo(app, OPENED, found);

    await shownOpened();
    expect(effectStatus(LOWPASS_SHOWN)).toBeNull();
  });

  it("after the reopen at launch, the launch project's missing effect greys nothing on the project reopened", async () => {
    const bridge = await launchingToReopen(LEFT, missing(missingInItsSlot), OPENED);
    bridge.pluginsGate = new Promise(() => {});
    bridge.pluginsView = found;

    await act(async () => bridge.finishReopen());

    await shownOpened();
    expect(effectStatus(LOWPASS_SHOWN)).toBeNull();
  });
});

describe("a plugins view of another project", () => {
  it("is ignored when it arrives late, after the new project shows", async () => {
    const { bridge } = await opened(LEFT, missing(missingInItsSlot), OPENED, found);
    await shownOpened();
    await waitFor(() => expect(bridge.pluginsProject).toBe(1));

    act(() => bridge.changePlugins(missing(missingInItsSlot), 0));

    expect(effectStatus(LOWPASS_SHOWN)).toBeNull();
  });

  it("is ignored when the new project's view arrives before the open's answer", async () => {
    const app = await launched(through(DELAY.id), found);
    opening(app.bridge, OPENED);
    app.bridge.holdOpen = true;
    app.bridge.pluginsView = missing(missingInItsSlot);
    await app.user.keyboard(OPEN);
    await waitFor(() => expect(app.bridge.openCalls).toBe(1));

    act(() => app.bridge.changePlugins(missing(missingInItsSlot), 1));

    expect(effectStatus("AUDelay (Apple)")).toBeNull();
    expect(shownEffect("AUDelay (Apple)")).not.toBeNull();
  });
});

describe("a plugin really missing in the project now shown", () => {
  it("still greys, as soon as the new project shows, after Open", async () => {
    await opened(through(DELAY.id), found, OPENED, missing(missingInItsSlot));

    await waitFor(() => expect(effectStatus(LOWPASS_SHOWN)).not.toBeNull());
  });

  it("still greys, as soon as the new project shows, after New", async () => {
    const app = await launched(through(DELAY.id), found);

    await newWith(app, OPENED, missing(missingInItsSlot));

    await waitFor(() => expect(effectStatus(LOWPASS_SHOWN)).not.toBeNull());
  });

  it("still greys, as soon as the backup shows, after Revert", async () => {
    const app = await launched(through(DELAY.id), found);

    await revertedTo(app, OPENED, missing(missingInItsSlot));

    await waitFor(() => expect(effectStatus(LOWPASS_SHOWN)).not.toBeNull());
  });

  it("still greys, as soon as the project reopened shows, after the reopen at launch", async () => {
    const bridge = await launchingToReopen(through(DELAY.id), found, OPENED);
    bridge.pluginsView = missing(missingInItsSlot);

    await act(async () => bridge.finishReopen());

    await waitFor(() => expect(effectStatus(LOWPASS_SHOWN)).not.toBeNull());
  });

  it("still greys when both projects have the same plugin missing in the same slot", async () => {
    await opened(LEFT, missing(missingInItsSlot), through(NOT_INSTALLED), missing(missingInItsSlot));

    await waitFor(() => expect(shownName()).toBe("dembow"));

    await waitFor(() => expect(effectStatus(NOT_INSTALLED)).not.toBeNull());
  });

  it("greys by the new project's view told while the page asked, once the answer is in", async () => {
    const app = await launched(through(DELAY.id), found);
    opening(app.bridge, OPENED);
    let answer = () => {};
    app.bridge.pluginsGate = new Promise((given) => (answer = given));
    await app.user.keyboard(OPEN);
    await shownOpened();

    act(() => app.bridge.changePlugins(missing(missingInItsSlot)));
    expect(effectStatus(LOWPASS_SHOWN)).toBeNull();
    await act(async () => answer());

    expect(effectStatus(LOWPASS_SHOWN)).not.toBeNull();
  });
});

const STOPPED = `The plugin “${DLS.id}” on “${track.name}” stopped, so that track is silent. Restart it to hear it again.`;
const stoppedOnTheTrack = { strip: "track" as const, track: track.id, notice: STOPPED };
const notice = () => screen.queryByRole("alert")?.textContent ?? null;
const restart = () => screen.queryByRole("button", { name: "Restart" });

describe("a plugin-stopped notice", () => {
  it("about the song just left, arriving after Open, shows nothing and offers no Restart", async () => {
    const { bridge } = await opened(project, found, OPENED, found);
    await shownOpened();
    await waitFor(() => expect(bridge.pluginsProject).toBe(1));

    act(() => bridge.stopPlugin(stoppedOnTheTrack, 0));

    expect(notice()).toBeNull();
    expect(restart()).toBeNull();
  });

  it("about the song just left, told while the page asks, never shows", async () => {
    const app = await launched(project, found);
    opening(app.bridge, OPENED);
    let answer = () => {};
    app.bridge.pluginsGate = new Promise((given) => (answer = given));
    await app.user.keyboard(OPEN);
    await shownOpened();

    act(() => app.bridge.stopPlugin(stoppedOnTheTrack, 0));
    await act(async () => answer());

    expect(notice()).toBeNull();
    expect(restart()).toBeNull();
  });

  it("on screen when another song is opened goes, with its Restart", async () => {
    const { bridge, user } = await launched(project, found);
    act(() => bridge.stopPlugin(stoppedOnTheTrack));
    expect(restart()).not.toBeNull();
    opening(bridge, OPENED);

    await user.keyboard(OPEN);
    await shownOpened();

    expect(notice()).toBeNull();
    expect(restart()).toBeNull();
  });

  it("about the song now open still shows, and Restart restarts its strip", async () => {
    const { bridge, user } = await opened(project, found, OPENED, found);
    await shownOpened();
    await waitFor(() => expect(bridge.pluginsProject).toBe(1));

    act(() => bridge.stopPlugin(stoppedOnTheTrack, 1));
    expect(notice()).toBe(STOPPED);
    await user.click(restart()!);

    expect(bridge.restartPluginCalls).toEqual([{ strip: "track", track: track.id }]);
  });

  it("about the song now open, told while the page asks, shows once the answer names it", async () => {
    const app = await launched(project, found);
    opening(app.bridge, OPENED);
    let answer = () => {};
    app.bridge.pluginsGate = new Promise((given) => (answer = given));
    await app.user.keyboard(OPEN);
    await shownOpened();

    act(() => app.bridge.stopPlugin(stoppedOnTheTrack, 1));
    expect(restart()).toBeNull();
    await act(async () => answer());

    expect(notice()).toBe(STOPPED);
    expect(restart()).not.toBeNull();
  });
});
