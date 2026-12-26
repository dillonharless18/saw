import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

type Fake = ReturnType<typeof createFakeBridge>;

afterEach(cleanup);

const twoTracks: ProjectView = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

interface Raised {
  readonly unsaved: boolean;
  readonly raise: (bridge: Fake) => void;
}

const DIALOGS: readonly [string, string, Raised][] = [
  ["Settings", "dialog", { unsaved: false, raise: (bridge) => bridge.chooseSettingsFromMenu() }],
  ["New project", "dialog", { unsaved: false, raise: (bridge) => bridge.chooseFromFileMenu("new") }],
  ["Unsaved changes", "alertdialog", { unsaved: true, raise: (bridge) => bridge.chooseFromFileMenu("open") }],
  ["Save Layout", "dialog", { unsaved: false, raise: (bridge) => bridge.chooseLayoutFromMenu({ type: "saveAs" }) }],
];

async function underADialog(name: string, role: string, { unsaved, raise }: Raised) {
  const bridge = createFakeBridge({ ...twoTracks, unsaved });
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  await act(async () => raise(bridge));
  await screen.findByRole(role, { name });
  return bridge;
}

describe.each(DIALOGS)("the native menus while %s is up", (name, role, raise) => {
  it("add, copy and delete no track from the Track menu", async () => {
    const bridge = await underADialog(name, role, raise);
    const commandsBefore = bridge.commands.length;

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "newTrack", sound: "synth" }));
    await act(async () => bridge.chooseFromTheTrackMenu({ type: "newBus" }));
    await act(async () => bridge.chooseFromTheTrackMenu({ type: "duplicate" }));
    await act(async () => bridge.chooseFromTheTrackMenu({ type: "delete" }));

    expect(bridge.addTrackCalls).toBe(0);
    expect(bridge.duplicateCalls).toEqual([]);
    expect(bridge.commands.slice(commandsBefore)).toEqual([]);
    expect(screen.getByRole(role, { name })).not.toBeNull();
  });

  it("flip no track switch from the Track menu, and send its tick back as the track has it", async () => {
    const bridge = await underADialog(name, role, raise);
    const looksBefore = bridge.trackMenuLooks.length;

    await act(async () => bridge.chooseFromTheTrackMenu({ type: "shownOnOthers" }));

    expect(bridge.trackSettingCalls).toEqual([]);
    await waitFor(() => expect(bridge.trackMenuLooks.length).toBeGreaterThan(looksBefore));
    expect(bridge.trackMenuLooks.at(-1)).toMatchObject({ shownOnOthers: { ticked: true } });
  });

  it("change no track heads from View ▸ Track Heads, and send the tick back as the project has it", async () => {
    const bridge = await underADialog(name, role, raise);
    const tickedBefore = bridge.ticked.length;

    await act(async () => bridge.chooseTrackHeadFromMenu("pan"));

    expect(bridge.settingTrackHeadsCalls).toEqual([]);
    await waitFor(() => expect(bridge.ticked.slice(tickedBefore)).toEqual([twoTracks.trackHeads]));
  });
});
