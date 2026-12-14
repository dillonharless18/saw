import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project } from "../testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";
import { untilShownAsEdited } from "../testing/projectTitle";
import { queryTrackHeadSwitch, trackMenuItem } from "../testing/trackMenu";

afterEach(cleanup);

const twoTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass", { sound: "bass" })] };

const viewCall = (id: string, input: object): ToolCall => ({
  id,
  name: "set_view",
  input: { track: "", grid: "unchanged", select: "unchanged", ...input },
});

async function renderApp(scripts: Script[] = [], bridge = createFakeBridge(twoTracks)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const trackList = () => screen.getByRole("navigation", { name: "Tracks" });
const inList = (name: string, role: "slider" | "button") => within(trackList()).queryByRole(role, { name });

describe("the parts of the track heads", () => {
  it("are all shown as the project keeps them, those it keeps hidden left out from the start and unticked in the menu", async () => {
    const bridge = createFakeBridge({ ...twoTracks, trackHeads: { pan: false, send: true, notesBehind: false } });

    await renderApp([], bridge);

    await waitFor(() => expect(inList("Bass: pan", "slider")).toBeNull());
    expect(inList("Bass: reverb send", "slider")).not.toBeNull();
    expect(queryTrackHeadSwitch("Bass", "On others")).toBeNull();
    expect(trackMenuItem("Bass", "On others")).toBeTruthy();
    expect(inList("Bass: volume", "slider")).not.toBeNull();
    expect(inList("Bass: mute", "button")).not.toBeNull();
    expect(bridge.ticked.at(-1)).toEqual({ pan: false, send: true, notesBehind: false });
  });

  it("follow View ▸ Track Heads, hiding a part and showing it again, saved with the project and ticked in the menu", async () => {
    const { bridge } = await renderApp();
    expect(inList("Bass: pan", "slider")).not.toBeNull();

    await act(async () => bridge.chooseTrackHeadFromMenu("pan"));
    await act(async () => bridge.chooseTrackHeadFromMenu("notesBehind"));
    expect(inList("Bass: pan", "slider")).toBeNull();
    expect(queryTrackHeadSwitch("Bass", "Others here")).toBeNull();
    expect(bridge.settingTrackHeadsCalls.at(-1)).toEqual({ pan: false, send: true, notesBehind: false });
    await waitFor(() => expect(bridge.ticked.at(-1)).toEqual({ pan: false, send: true, notesBehind: false }));
    await untilShownAsEdited();

    await act(async () => bridge.chooseTrackHeadFromMenu("pan"));
    await act(async () => bridge.chooseTrackHeadFromMenu("notesBehind"));
    expect(inList("Bass: pan", "slider")).not.toBeNull();
    expect(queryTrackHeadSwitch("Bass", "Others here")).not.toBeNull();
  });

  it("build on each other when two are chosen before the project answers", async () => {
    const { bridge } = await renderApp();

    await act(async () => {
      bridge.chooseTrackHeadFromMenu("pan");
      bridge.chooseTrackHeadFromMenu("send");
    });

    expect(bridge.settingTrackHeadsCalls).toEqual([
      { pan: false, send: true, notesBehind: true },
      { pan: false, send: false, notesBehind: true },
    ]);
    await waitFor(() => expect(inList("Bass: reverb send", "slider")).toBeNull());
    expect(inList("Bass: pan", "slider")).toBeNull();
  });

  it("tick the menu back as the project shows them when a choice is refused, and say so", async () => {
    const { bridge } = await renderApp();
    bridge.trackHeadsRefusal = "the disk is full";
    const ticks = bridge.ticked.length;

    await act(async () => bridge.chooseTrackHeadFromMenu("pan"));

    await waitFor(() => expect(bridge.ticked.length).toBe(ticks + 1));
    expect(bridge.ticked.at(-1)).toEqual({ pan: true, send: true, notesBehind: true });
    expect(await screen.findByText("Could not change the track heads: the disk is full")).toBeTruthy();
    expect(inList("Bass: pan", "slider")).not.toBeNull();
  });

  it("leave out the knobs' line when neither knob is left for it, with Duplicate and Delete still in the track's menu", async () => {
    const { bridge } = await renderApp();

    for (const part of ["pan", "send", "notesBehind"] as const) await act(async () => bridge.chooseTrackHeadFromMenu(part));

    const mix = within(trackList()).getByRole("group", { name: "Bass: mix" });
    expect(mix.parentElement?.querySelector(".track-tools")).toBeNull();
    expect(trackMenuItem("Bass", "Delete")).toBeTruthy();
    expect(trackMenuItem("Bass", "Duplicate")).toBeTruthy();
    expect(trackMenuItem("Bass", "On others")).toBeTruthy();
  });

  it("are set by Claude through set_view, keeping the parts not asked for, and Claude is told what it set", async () => {
    const { bridge, provider, user } = await renderApp([
      asks(viewCall("v1", { pan_knobs: "off", notes_behind_switches: "off" })),
      says("The track heads are tidier."),
    ]);

    await askClaude(user, "tidy up the track heads", "The track heads are tidier.");

    expect(bridge.settingTrackHeadsCalls).toEqual([{ pan: false, send: true, notesBehind: false }]);
    await waitFor(() => expect(inList("Bass: pan", "slider")).toBeNull());
    expect(queryTrackHeadSwitch("Bass", "Others here")).toBeNull();
    expect(inList("Bass: reverb send", "slider")).not.toBeNull();
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain(
      "Each track head hides its pan knob and notes-behind switches, saved with the project and not an undo step",
    );
  });

  it("are offered to Claude as three switches, and named in the system prompt", async () => {
    const { provider, user } = await renderApp([asks(viewCall("v1", { send_knobs: "off" })), says("Done.")]);

    await askClaude(user, "hide the send knobs", "Done.");

    const offered = offeredTool(provider.requests[0], "set_view").inputSchema as { properties: Record<string, { enum?: string[] }> };
    for (const field of ["pan_knobs", "send_knobs", "notes_behind_switches"]) {
      expect(offered.properties[field].enum).toEqual(["on", "off", "unchanged"]);
    }
    expect(provider.requests[0].system).toContain("set_view pan_knobs, send_knobs and notes_behind_switches show or hide");
  });
});
