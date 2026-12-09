import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { EditorAnswer } from "./bridge";
import { createFakeBridge, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { high, low, pressKey, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;

async function renderApp() {
  const bridge = createFakeBridge({ ...project, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })] });
  await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
  return bridge;
}

const showing = () => screen.getByRole("navigation", { name: "Tracks" }).querySelector("button.track.is-shown")?.textContent;

async function answered(asking: Promise<EditorAnswer>): Promise<EditorAnswer> {
  let answer: EditorAnswer | undefined;
  await act(async () => {
    answer = await asking;
  });
  return answer as EditorAnswer;
}

describe("what the shell asks the page for an outside app", () => {
  it("is answered with the notes the user selected, the track showing and the range in view", async () => {
    const bridge = await renderApp();
    await pressKey("a", { metaKey: true });

    const seen = await answered(bridge.askEditor({ type: "seen" }));

    expect(seen).toMatchObject({
      type: "seen",
      selected: { notes: [{ clipId: low.clipId, noteId: low.noteId }, { clipId: high.clipId, noteId: high.noteId }] },
      showing: SYNTH,
    });
    expect(seen.type === "seen" && seen.inView !== null && seen.inView.endTick > seen.inView.startTick).toBe(true);
  });

  it("is answered with nothing selected when the user has selected nothing", async () => {
    const bridge = await renderApp();

    const seen = await answered(bridge.askEditor({ type: "seen" }));

    expect(seen).toMatchObject({ type: "seen", selected: { notes: [] }, showing: SYNTH });
  });

  it("is a view change the page shows at once, answered with what was done", async () => {
    const bridge = await renderApp();

    const shown = await answered(bridge.askEditor({ type: "show", change: { gridTicks: 480, select: { startBar: 1, endBar: 2, startBeat: null, endBeat: null, pitches: "", how: "replace" } } }));

    expect(shown).toEqual({ type: "shown", done: ["The Grid is 1/8", "2 note(s) selected in bars 1 to 2 of \"Synth\""] });
    expect((screen.getByLabelText("Grid") as HTMLSelectElement).selectedOptions[0].textContent).toBe("1/8");
    expect(screen.getByText("2 notes selected")).toBeTruthy();
    const seen = await answered(bridge.askEditor({ type: "seen" }));
    expect(seen).toMatchObject({ selected: { notes: [{ noteId: low.noteId }, { noteId: high.noteId }] } });
  });

  it("is refused in the page's own words when the view cannot change, and nothing changes", async () => {
    const bridge = await renderApp();

    const shown = await answered(bridge.askEditor({ type: "show", change: { track: "Keys" } }));

    expect(shown).toEqual({ type: "refused", words: 'nothing was changed: there is no track named "Keys". The tracks are: "Synth", "Bass".' });
    expect(showing()).toBe("Synth");
  });

  it("sets the switches for other tracks' notes as the assistant's set_notes_behind does, and says what was done", async () => {
    const bridge = await renderApp();

    const shown = await answered(bridge.askEditor({ type: "show", change: { behindAll: false, behindTrack: "Bass", onOthers: null, othersHere: false } }));

    expect(shown).toMatchObject({ type: "shown" });
    expect(bridge.othersShownCalls).toEqual([false]);
    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "showsOthers", on: false } }]);
  });

  it("refuses the switches of a track there is none of in the assistant's words, and nothing changes", async () => {
    const bridge = await renderApp();

    const shown = await answered(bridge.askEditor({ type: "show", change: { behindAll: null, behindTrack: "Keys", onOthers: true, othersHere: null } }));

    expect(shown).toEqual({ type: "refused", words: 'nothing was changed: there is no track named "Keys". The tracks are: "Synth", "Bass".' });
    expect(bridge.othersShownCalls).toEqual([]);
    expect(bridge.trackSettingCalls).toEqual([]);
  });

  it("brings the bars asked for into view, and the next ask reads them in view", async () => {
    const bridge = await renderApp();
    const BAR_TICKS = project.ticksPerBar;

    const shown = await answered(bridge.askEditor({ type: "show", change: { bars: { startBar: 2, endBar: 2 } } }));
    const seen = await answered(bridge.askEditor({ type: "seen" }));

    expect(shown).toEqual({ type: "shown", done: ["Bar 2 in view"] });
    expect(seen).toMatchObject({ inView: { startTick: BAR_TICKS, endTick: 2 * BAR_TICKS } });
  });

  it("shows another track when asked to", async () => {
    const bridge = await renderApp();

    const shown = await answered(bridge.askEditor({ type: "show", change: { track: "Bass" } }));

    expect(shown).toMatchObject({ type: "shown" });
    expect(showing()).toBe("Bass");
  });
});
