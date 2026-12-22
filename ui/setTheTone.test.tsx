import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView, ToneReading } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { anExample, aReading, drumsAt } from "./testing/toneFixture";
import { smallJobsProfile, type CreateProvider } from "./model/askingAsKept";
import { LENSES } from "./model/lenses";
import { LENS_SYSTEM } from "./model/lensSuggestion";
import { createScriptedProvider, says, type Script } from "./testing/scriptedProvider";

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

const LENS_UNREADABLE = says("A lens? Hard to say.");

async function renderApp(open: ProjectView = project, lensReply: Script = LENS_UNREADABLE, apiKey: string | null = "test-key") {
  const bridge = createFakeBridge(open);
  bridge.apiKey = apiKey;
  bridge.pickedExamples = { pick: 4, names: ["First Song.mp3", "second.m4a", "Third.wav"] };
  bridge.measuredExamples = examples;
  bridge.readingOf = () => reading;
  const aside = createScriptedProvider(lensReply);
  const chat = createScriptedProvider();
  const createProvider: CreateProvider = (_apiKey, readProfile) => (readProfile === smallJobsProfile ? aside : chat);
  await renderLoaded(<App bridge={bridge} createProvider={createProvider} />);
  const setTheTone = () => act(async () => bridge.chooseFromFileMenu("setTheTone"));
  return { bridge, aside, chat, setTheTone, user: userEvent.setup() };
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

const SUGGESTED = says('{"lenses": ["rnb-gospel", "hip-hop", "pop"], "why": "Swung 16ths at 92 bpm with the snare on 2 and 4."}');

const lensTicked = () => (inTheCard().getByRole("checkbox", { name: "Set the lens" }) as HTMLInputElement).checked;

const lensChoices = () => inTheCard().queryByRole("radiogroup", { name: "Lens choices" });

describe("Claude's lens suggestion on The tone", () => {
  it("shows Claude's lens ticked, two others beside it, why, and See all", async () => {
    const { setTheTone } = await renderApp(project, SUGGESTED);

    await setTheTone();

    await waitFor(() => expect(lensChoices()).not.toBeNull());
    const radios = within(lensChoices() as HTMLElement).getAllByRole("radio") as HTMLInputElement[];
    expect(radios.map((radio) => radio.parentElement?.textContent?.trim())).toEqual(["R&B & Gospel, Claude's suggestion", "Hip-hop", "Pop"]);
    expect(radios.map((radio) => radio.checked)).toEqual([true, false, false]);
    expect(lensTicked()).toBe(true);
    expect(inTheCard().getByText("Swung 16ths at 92 bpm with the snare on 2 and 4.")).toBeTruthy();
    expect(inTheCard().getByRole("button", { name: "See all" })).toBeTruthy();
    expect(inTheCard().queryByRole("combobox", { name: "Lens" })).toBeNull();
  });

  it("asks once, with the measurements and no file names, on its own small request", async () => {
    const { aside, chat, setTheTone } = await renderApp(project, SUGGESTED);

    await setTheTone();

    await waitFor(() => expect(lensChoices()).not.toBeNull());
    expect(aside.requests).toHaveLength(1);
    expect(aside.requests[0].system).toBe(LENS_SYSTEM);
    expect(aside.requests[0].tools).toEqual([]);
    expect(JSON.stringify(aside.requests[0])).not.toMatch(/First Song|second\.m4a|Third\.wav/);
    expect(chat.requests).toEqual([]);
  });

  it("accepts Claude's lens when left as it is", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, SUGGESTED);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: "rnb-gospel" });
  });

  it("accepts one of the two others when picked", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, SUGGESTED);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    await user.click(inTheCard().getByRole("radio", { name: "Hip-hop" }));
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: "hip-hop" });
  });

  it("changes no lens when the lens row is unticked", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, SUGGESTED);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    await user.click(inTheCard().getByRole("checkbox", { name: "Set the lens" }));
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: false, lens: null });
  });

  it("See all opens every lens to pick from", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, SUGGESTED);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    await user.click(inTheCard().getByRole("button", { name: "See all" }));
    const all = inTheCard().getByRole("combobox", { name: "Lens" });
    expect(within(all).getAllByRole("option").map((option) => option.getAttribute("value"))).toEqual(["", ...LENSES.map((lens) => lens.id)]);
    await user.selectOptions(all, "latin");

    expect(lensTicked()).toBe(true);
    expect((within(lensChoices() as HTMLElement).getAllByRole("radio") as HTMLInputElement[]).some((radio) => radio.checked)).toBe(false);
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));
    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: "latin" });
  });

  it("with Claude off, the row is the plain picker, says Claude didn't suggest one, and nothing is asked", async () => {
    const { aside, setTheTone } = await renderApp(project, SUGGESTED, null);

    await setTheTone();

    expect(inTheCard().getByRole("combobox", { name: "Lens" })).toBeTruthy();
    expect(lensChoices()).toBeNull();
    expect(inTheCard().queryByRole("button", { name: "See all" })).toBeNull();
    expect(inTheCard().getByText("Claude didn't suggest a lens.")).toBeTruthy();
    expect(lensTicked()).toBe(false);
    expect(aside.requests).toEqual([]);
  });

  it("when Claude's answer can't be had, the row is the plain picker and says so", async () => {
    const { setTheTone } = await renderApp(project, new Error("offline"));

    await setTheTone();

    expect(await inTheCard().findByText("Claude didn't suggest a lens.")).toBeTruthy();
    expect(inTheCard().getByRole("combobox", { name: "Lens" })).toBeTruthy();
    expect(lensChoices()).toBeNull();
    expect(lensTicked()).toBe(false);
  });

  it("keeps a lens picked by hand while Claude is still asked", async () => {
    const { aside, bridge, setTheTone, user } = await renderApp(project, SUGGESTED);
    let answer = () => {};
    aside.gate = new Promise((resolve) => (answer = resolve));
    await setTheTone();

    expect(inTheCard().getByText("Asking Claude for a lens…")).toBeTruthy();
    await user.selectOptions(inTheCard().getByRole("combobox", { name: "Lens" }), "jazz");
    await act(async () => answer());

    await waitFor(() => expect(lensChoices()).not.toBeNull());
    expect((inTheCard().getByRole("combobox", { name: "Lens" }) as HTMLSelectElement).value).toBe("jazz");
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));
    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: "jazz" });
  });
});

const jazzMetal = { name: "Jazz-metal", parts: ["jazz.harmony", "metal.groove"] };

const grooveBox = () => inTheCard().queryByRole("checkbox", { name: /groove & drums$/ }) as HTMLInputElement | null;

const POP = says('{"lenses": ["pop"], "why": "Bright."}');

const HIP_HOP_BY_TEMPO = "Your examples run at 92 bpm; Hip-hop's Groove & drums runs at 85–95 bpm or 140–160 bpm.";

describe("saved lenses on The tone", () => {
  it("offers them by name under Your lenses, and accepting one gives the project its copy", async () => {
    const { bridge, setTheTone, user } = await renderApp();
    bridge.savedLensesKept = { lenses: [jazzMetal, { name: "Gone", parts: ["polka.groove"] }], trouble: null };
    await setTheTone();
    await waitFor(() => expect(inTheCard().getByText("Claude didn't suggest a lens.")).toBeTruthy());

    const menu = inTheCard().getByRole("combobox", { name: "Lens" });
    await waitFor(() => expect(within(menu).queryByRole("group", { name: "Your lenses" })).not.toBeNull());
    expect(within(within(menu).getByRole("group", { name: "Your lenses" })).getAllByRole("option").map((option) => option.textContent)).toEqual(["Jazz-metal"]);
    await user.selectOptions(menu, "Jazz-metal");
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: jazzMetal });
  });

  it("shows Claude's suggestion of a saved lens by its name, having listed it in the request", async () => {
    const { aside, bridge, setTheTone, user } = await renderApp(project, says('{"lenses": ["jazz-metal", "jazz"], "why": "Swung, and heavy."}'));
    bridge.savedLensesKept = { lenses: [jazzMetal], trouble: null };
    await setTheTone();

    await waitFor(() => expect(lensChoices()).not.toBeNull());
    const radios = within(lensChoices() as HTMLElement).getAllByRole("radio");
    expect(radios.map((radio) => radio.parentElement?.textContent?.trim())).toEqual(["Jazz-metal, Claude's suggestion", "Jazz"]);
    expect(JSON.stringify(aside.requests[0])).toContain("Jazz-metal");
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));
    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: jazzMetal });
  });
});

describe("the Groove & drums part The tone suggests", () => {
  it("offers the groove the measured tempo fits, unticked, with its reason in one sentence", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, POP);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    expect(grooveBox()?.parentElement?.textContent?.trim()).toBe("Use Hip-hop's groove & drums");
    expect(grooveBox()?.checked).toBe(false);
    expect(inTheCard().getByText(HIP_HOP_BY_TEMPO)).toBeTruthy();
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));
    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: "pop" });
  });

  it("ticked, accepts the lens picked with its Groove & drums part put in", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, POP);
    await setTheTone();
    await waitFor(() => expect(grooveBox()).not.toBeNull());

    await user.click(grooveBox() as HTMLInputElement);
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    const { lens } = bridge.acceptToneCalls[0];
    expect(lens).toMatchObject({ parts: ["pop.harmony", "pop.melody", "hip-hop.groove", "pop.form", "pop.sound", "pop.words"] });
    expect(typeof lens === "object" && lens !== null ? lens.name : "").toContain("Hip-hop groove & drums");
  });

  it("holds the groove back, saying why, when the blend would pass 600 tokens", async () => {
    const { bridge, setTheTone, user } = await renderApp(project, SUGGESTED);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    expect(grooveBox()?.disabled).toBe(true);
    expect(inTheCard().getByText(/^With R&B & Gospel's other parts this blend is about \d+ tokens, over 600/)).toBeTruthy();
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));
    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: "rnb-gospel" });
  });

  it("takes Claude's groove and its reason when they fit the measured tempo and swing", async () => {
    const { setTheTone } = await renderApp(project, says('{"lenses": ["pop"], "why": "Bright.", "groove": "rnb-gospel", "grooveWhy": "Swung 16ths at 92 bpm, the clap on 2 and 4."}'));
    await setTheTone();

    await waitFor(() => expect(grooveBox()?.parentElement?.textContent?.trim()).toBe("Use R&B & Gospel's groove & drums"));
    expect(inTheCard().getByText("Swung 16ths at 92 bpm, the clap on 2 and 4.")).toBeTruthy();
  });

  it("hides the row when the lens picked already has that groove", async () => {
    const { setTheTone, user } = await renderApp(project, SUGGESTED);
    await setTheTone();
    await waitFor(() => expect(lensChoices()).not.toBeNull());

    await user.click(within(lensChoices() as HTMLElement).getByRole("radio", { name: /Hip-hop/ }));

    expect(grooveBox()).toBeNull();
  });

  it("is offered with Claude off, and ticked alone gives the project's lens that groove", async () => {
    const { bridge, setTheTone, user } = await renderApp({ ...project, lens: "jazz" }, LENS_UNREADABLE, null);
    await setTheTone();

    await waitFor(() => expect(grooveBox()).not.toBeNull());
    await user.click(grooveBox() as HTMLInputElement);
    await user.click(inTheCard().getByRole("button", { name: "Accept" }));

    expect(bridge.acceptToneCalls[0]).toMatchObject({ lensChanged: true, lens: { parts: ["jazz.harmony", "jazz.melody", "hip-hop.groove", "jazz.bass"] } });
  });
});
