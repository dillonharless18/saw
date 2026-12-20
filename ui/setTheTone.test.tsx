import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView, ToneReading } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { anExample, aReading, drumsAt } from "./testing/toneFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const reading: ToneReading = aReading({
  examples: 3,
  tempo: [
    { bpm: 92, group: 0, fold: "asRead", examples: [0, 1], drums: drumsAt(16, [0, 1, 2]) },
    { bpm: 46, group: 0, fold: "half", examples: [0, 1], drums: drumsAt(16, [0, 1, 2]) },
    { bpm: 184, group: 0, fold: "double", examples: [0, 1], drums: null },
    { bpm: 140, group: 1, fold: "asRead", examples: [2], drums: null },
  ],
  tempoSelected: 0,
  key: [{ root: 9, minor: true, examples: [0, 1, 2], strength: 2, relativeRoot: 0 }],
  keySelected: 0,
  swing: [{ step: "1/16", percent: 58, low: 56, high: 61, examples: [0, 1] }],
  swingSelected: 0,
});

const examples = [92, 93, 140].map(anExample);

async function renderApp(open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  bridge.pickedExamples = { pick: 4, names: ["First Song.mp3", "second.m4a", "Third.wav"] };
  bridge.measuredExamples = examples;
  bridge.readingOf = () => reading;
  await renderLoaded(<App bridge={bridge} />);
  const setTheTone = () => act(async () => bridge.chooseFromFileMenu("setTheTone"));
  return { bridge, setTheTone, user: userEvent.setup() };
}

const theCard = () => screen.queryByRole("region", { name: "The tone" });
const inTheCard = () => within(screen.getByRole("region", { name: "The tone" }));

describe("Set the Tone… from the File menu", () => {
  it("measures each example picked, one after another, then shows The tone with the examples named and numbered", async () => {
    const { bridge, setTheTone } = await renderApp();

    await setTheTone();

    expect(bridge.pickExamplesCalls).toBe(1);
    expect(bridge.measureCalls).toEqual([0, 1, 2].map((index) => ({ pick: 4, index })));
    expect(bridge.toneReadingCalls).toEqual([examples]);
    expect(inTheCard().getAllByRole("listitem").map((item) => item.textContent)).toEqual(["1. First Song.mp3", "2. second.m4a", "3. Third.wav"]);
  });

  it("says which example it is measuring while it measures", async () => {
    const { bridge } = await renderApp();
    let measure = () => {};
    bridge.measureGate = new Promise((resolve) => (measure = resolve));

    bridge.chooseFromFileMenu("setTheTone");

    expect(await screen.findByText("Measuring example 1 of 3…")).toBeTruthy();
    await act(async () => measure());
    await waitFor(() => expect(theCard()).not.toBeNull());
    expect(screen.queryByText(/Measuring example/)).toBeNull();
  });

  it("shows a tickbox per row, ticked where the examples agree, and the choices where they disagree", async () => {
    const { setTheTone } = await renderApp();

    await setTheTone();

    const card = inTheCard();
    expect((card.getByRole("checkbox", { name: "Set the tempo" }) as HTMLInputElement).checked).toBe(true);
    expect((card.getByRole("checkbox", { name: "Set the key" }) as HTMLInputElement).checked).toBe(true);
    expect((card.getByRole("checkbox", { name: "Set the swing" }) as HTMLInputElement).checked).toBe(true);
    expect((card.getByRole("checkbox", { name: "Set the lens" }) as HTMLInputElement).checked).toBe(false);
    const tempos = within(card.getByRole("radiogroup", { name: "Tempo choices" })).getAllByRole("radio");
    expect(tempos.map((radio) => radio.parentElement?.textContent?.trim())).toEqual([
      "92 bpm (examples 1, 2)",
      "46 bpm, half of 92",
      "184 bpm, double 92",
      "140 bpm (example 3)",
    ]);
    expect((tempos[0] as HTMLInputElement).checked).toBe(true);
    expect(card.getByRole("radio", { name: /C major, the relative major/ })).toBeTruthy();
    expect(card.getByRole("table", { name: "Drum habits" })).toBeTruthy();
    expect(card.getByText("−9 LUFS integrated (−10 to −8), crest 8 dB")).toBeTruthy();
  });

  it("accepts the ticked rows as one step, without the files' names, and one Undo takes it back", async () => {
    const { bridge, setTheTone, user } = await renderApp();
    await setTheTone();
    const card = inTheCard();

    await user.click(card.getByRole("radio", { name: "46 bpm, half of 92" }));
    await user.click(card.getByRole("checkbox", { name: "Set the swing" }));
    await user.selectOptions(card.getByRole("combobox", { name: "Lens" }), "jazz");
    await user.click(card.getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls).toEqual([
      { tempoBpm: 46, key: { root: 9, scale: "minor" }, lensChanged: true, lens: "jazz", examples, swing: null },
    ]);
    expect(JSON.stringify(bridge.acceptToneCalls)).not.toMatch(/First Song|second\.m4a|Third\.wav/);
    await waitFor(() => expect(theCard()).toBeNull());
    expect(screen.queryByRole("alert")).toBeNull();
    expect((screen.getByLabelText("Tempo") as HTMLInputElement)).toHaveProperty("value", "46");

    bridge.respondHistory = () => ({ project: { ...project, redoStep: 1 }, notes: [] });
    await user.keyboard("{Meta>}z{/Meta}");

    expect(bridge.undoCalls).toBe(1);
    await waitFor(() => expect((screen.getByLabelText("Tempo") as HTMLInputElement)).toHaveProperty("value", String(project.tempoBpm)));
  });

  it("dismissing changes nothing and lets the files go", async () => {
    const { bridge, setTheTone, user } = await renderApp();
    await setTheTone();

    await user.click(inTheCard().getByRole("button", { name: "Dismiss" }));

    expect(theCard()).toBeNull();
    expect(bridge.acceptToneCalls).toEqual([]);
    expect(bridge.forgetToneExamplesCalls).toBe(1);
  });

  it("shows nothing when no file was picked", async () => {
    const { bridge, setTheTone } = await renderApp();
    bridge.pickedExamples = null;

    await setTheTone();

    expect(bridge.measureCalls).toEqual([]);
    expect(theCard()).toBeNull();
  });

  it("says why when an example cannot be measured, lets the files go and shows no card", async () => {
    const { bridge, setTheTone } = await renderApp();
    bridge.refuseMeasuring = "Could not measure “second.m4a”: it could not be opened";

    await setTheTone();

    expect(screen.getByRole("alert").textContent).toBe("Could not measure “second.m4a”: it could not be opened");
    expect(bridge.forgetToneExamplesCalls).toBe(1);
    expect(theCard()).toBeNull();
  });

  it("says why when the tone cannot be set, and keeps the card up", async () => {
    const { bridge, setTheTone, user } = await renderApp();
    bridge.refuseAcceptTone = "the project is recording";
    await setTheTone();

    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    expect(await screen.findByText("Could not set the tone: the project is recording")).toBeTruthy();
    expect(theCard()).not.toBeNull();
  });

  it("takes the card down while a new pick is made, so the old one cannot be accepted over it", async () => {
    const { bridge, setTheTone } = await renderApp();
    await setTheTone();
    let pick = () => {};
    bridge.examplesPanelGate = new Promise((resolve) => (pick = resolve));

    bridge.chooseFromFileMenu("setTheTone");

    await waitFor(() => expect(theCard()).toBeNull());
    await act(async () => pick());
    await waitFor(() => expect(theCard()).not.toBeNull());
    expect(bridge.acceptToneCalls).toEqual([]);
  });

  it("takes the card down and lets the files go when another project opens", async () => {
    const { bridge, setTheTone } = await renderApp();
    bridge.pickedInOpenPanel = { name: "Other", project: { ...project, tempoBpm: 77 } };
    await setTheTone();

    await act(async () => bridge.chooseFromFileMenu("open"));

    await waitFor(() => expect(theCard()).toBeNull());
    expect(bridge.forgetToneExamplesCalls).toBe(1);
    expect(bridge.acceptToneCalls).toEqual([]);
  });
});
