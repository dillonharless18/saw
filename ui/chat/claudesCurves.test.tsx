import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { PointAsked, CurveSetting } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";
import { SYSTEM_PROMPT } from "./systemPrompt";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const FIRST_STEP = 1;

const curveCall = (id: string, track: string, setting: CurveSetting, points: PointAsked[], operation = "set_curve"): ToolCall => ({
  id,
  name: "change_track",
  input: { operation, track, name: "", sound: "none", amount: 0, setting, points },
});

const knobCurveCall = (id: string, track: string, place: number, knob: string, points: PointAsked[]): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "set_curve", track, name: knob, sound: "none", amount: place, setting: "control", points },
});

const pointCall = (id: string, points: PointAsked[]) => curveCall(id, "Synth", "volume", points, "change_point");

const fadesTheSynthIn: Script[] = [
  asks(curveCall("c1", "Synth", "volume", [
    { at: "1", value: 0, bend: 0 },
    { at: "5", value: 80, bend: 0 },
  ])),
  says("The synth fades in over bars 1 to 4."),
];

async function renderApp(scripts: Script[]) {
  const bridge = createFakeBridge(project);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const card = () => screen.findByRole("group", { name: "Project changed" });
const volumeSlider = () => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("slider", { name: "Synth: volume" });

describe("a curve Claude writes", () => {
  it("is a fade-in from 0 at bar 1 to the slider's value at bar 5, which the slider then follows", async () => {
    const { bridge, user } = await renderApp(fadesTheSynthIn);

    await askClaude(user, "fade the synth in over bars 1 to 4", "The synth fades in over bars 1 to 4.");

    expect(bridge.trackChanges).toEqual([
      { type: "setCurve", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "1", value: 0, bend: 0 }, { at: "5", value: 80, bend: 0 }] },
    ]);
    expect(volumeSlider().getAttribute("aria-readonly")).toBe("true");
    const shownAt = async (tick: number) => {
      await act(async () => bridge.emitPlayhead(tick));
      return Number(volumeSlider().getAttribute("aria-valuenow"));
    };
    expect([await shownAt(0), await shownAt(2 * BAR), await shownAt(4 * BAR), await shownAt(5 * BAR)]).toEqual([0, 40, 80, 80]);
  });

  it("has a card that says what changed in words, and the card's Undo takes it back", async () => {
    const { bridge, provider, user } = await renderApp(fadesTheSynthIn);

    await askClaude(user, "fade the synth in over bars 1 to 4", "The synth fades in over bars 1 to 4.");
    const shown = await card();
    expect(within(shown).getByText('Volume curve on "Synth": 0% at 1.1.000 → 80% at 5.1.000')).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: 'Done: Volume curve on "Synth": 0% at 1.1.000 → 80% at 5.1.000.', isError: false }],
    });

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    await waitFor(() => expect(volumeSlider().getAttribute("aria-readonly")).toBeNull());
    expect(within(await card()).getByText(/Undone/)).toBeTruthy();
  });

  it("is cleared with no points, with a card", async () => {
    const { user } = await renderApp([
      asks(curveCall("c1", "Synth", "volume", [{ at: "1", value: 0, bend: 0 }, { at: "5", value: 80, bend: 0 }])),
      says("Faded in."),
      asks(curveCall("c2", "Synth", "volume", [])),
      says("The fade is gone."),
    ]);

    await askClaude(user, "fade the synth in", "Faded in.");
    await askClaude(user, "take the fade off", "The fade is gone.");

    expect(screen.getByText('Cleared the volume curve on "Synth"')).toBeTruthy();
    expect(volumeSlider().getAttribute("aria-readonly")).toBeNull();
  });

  it("is refused in words, with no card, for a value out of range or a track there is not", async () => {
    const { bridge, provider, user } = await renderApp([
      asks(curveCall("c1", "Synth", "volume", [{ at: "1", value: 0, bend: 0 }, { at: "5", value: 120, bend: 0 }])),
      asks(curveCall("c2", "Choir", "volume", [{ at: "1", value: 0, bend: 0 }])),
      says("I couldn't do either."),
    ]);

    await askClaude(user, "fade the choir in", "I couldn't do either.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [
        { callId: "c1", content: "nothing was changed: a volume curve's values are whole numbers from 0 to 100 (got 120 at 5.1.000)", isError: true },
      ],
    });
    expect(provider.requests[2].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c2", content: 'nothing was changed: there is no track named "Choir". The tracks are: "Synth".', isError: true }],
    });
    expect(bridge.trackChanges).toHaveLength(2);
    expect(volumeSlider().getAttribute("aria-readonly")).toBeNull();
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });
});

describe("a curve Claude writes on an effect's knob", () => {
  it("reaches the core with the effect's place, the knob's name and values in its units or by name, with the card it is given back", async () => {
    const { bridge, provider, user } = await renderApp([
      asks(knobCurveCall("c1", "Synth", 1, "Cutoff", [{ at: "13", value: 200, bend: 0 }, { at: "17", value: "20000 Hz", bend: 0 }])),
      asks(knobCurveCall("c2", "", 2, "Mode", [{ at: "1", value: "High-pass", bend: 0 }])),
      says("The filter opens over the last four bars."),
    ]);

    await askClaude(user, "open the filter over the last four bars of the verse", "The filter opens over the last four bars.");

    expect(bridge.trackChanges).toEqual([
      { type: "setCurve", track: "Synth", setting: "control", to: "Cutoff", place: 1, points: [{ at: "13", value: 200, bend: 0 }, { at: "17", value: "20000 Hz", bend: 0 }] },
      { type: "setCurve", track: "", setting: "control", to: "Mode", place: 2, points: [{ at: "1", value: "High-pass", bend: 0 }] },
    ]);
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: 'Done: Cutoff curve of effect 1 on "Synth": 200 at 13.1.000 → 20000 Hz at 17.1.000.', isError: false }],
    });
  });

  it("is offered as the setting control, with a value that is a number or a name", async () => {
    const { provider, user } = await renderApp([says("Sure.")]);
    await askClaude(user, "what can you automate?", "Sure.");

    const changeTrack = provider.requests[0].tools.find((tool) => tool.name === "change_track");
    const { properties } = changeTrack!.inputSchema as { properties: Record<string, { enum?: string[]; description: string; items?: { properties: Record<string, { type: unknown }> } }> };
    expect(properties.setting.enum).toContain("control");
    expect(properties.setting.description).toContain("control: the knob name of the effect amount on track");
    expect(properties.points.items?.properties.value.type).toEqual(["integer", "string"]);
  });
});

describe("a point Claude places, moves or deletes", () => {
  const theSynthsVolume = () => volumeSlider().getAttribute("aria-valuenow");

  it("is at a beat, and two at one moment are a jump from 0 to 100", async () => {
    const { bridge, user } = await renderApp([
      asks(curveCall("c1", "Synth", "volume", [{ at: "3.2", value: 50, bend: 0 }])),
      says("A point at bar 3 beat 2."),
      asks(curveCall("c2", "Synth", "volume", [{ at: "5", value: 0, bend: 0 }, { at: "5", value: 100, bend: 0 }])),
      says("It jumps to full at bar 5."),
    ]);

    await askClaude(user, "put the synth at half on bar 3 beat 2", "A point at bar 3 beat 2.");
    await askClaude(user, "then from silence to full at bar 5", "It jumps to full at bar 5.");

    expect(bridge.trackChanges).toEqual([
      { type: "setCurve", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "3.2", value: 50, bend: 0 }] },
      { type: "setCurve", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "5", value: 0, bend: 0 }, { at: "5", value: 100, bend: 0 }] },
    ]);
    expect(screen.getByText('Volume curve on "Synth": 50% at 3.2.000')).toBeTruthy();
    expect(screen.getByText('Volume curve on "Synth": 0% at 5.1.000 → 100% at 5.1.000')).toBeTruthy();
    await act(async () => bridge.emitPlayhead(4 * BAR));
    expect(theSynthsVolume()).toBe("100");
  });

  it("is moved or deleted with change_point, and the others stay", async () => {
    const { bridge, user } = await renderApp([
      asks(curveCall("c1", "Synth", "volume", [{ at: "1", value: 0, bend: 0 }, { at: "3", value: 50, bend: 0 }, { at: "5", value: 80, bend: 0 }])),
      says("Three points."),
      asks(pointCall("c2", [{ at: "3.1.000", value: 50, bend: 0 }, { at: "3.3", value: 60, bend: 0 }])),
      asks(pointCall("c3", [{ at: "5", value: 80, bend: 0 }])),
      says("Moved one, deleted one."),
    ]);

    await askClaude(user, "write three points", "Three points.");
    await askClaude(user, "move the middle one and drop the last", "Moved one, deleted one.");

    expect(bridge.trackChanges.slice(1)).toEqual([
      { type: "changePoint", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "3.1.000", value: 50, bend: 0 }, { at: "3.3", value: 60, bend: 0 }] },
      { type: "changePoint", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "5", value: 80, bend: 0 }] },
    ]);
    expect(screen.getByText('Volume curve on "Synth": moved 50% at 3.1.000 to 60% at 3.3.000')).toBeTruthy();
    expect(screen.getByText('Volume curve on "Synth": deleted 80% at 5.1.000')).toBeTruthy();
    await act(async () => bridge.emitPlayhead(0));
    expect(theSynthsVolume()).toBe("0");
    await act(async () => bridge.emitPlayhead(6 * BAR));
    expect(theSynthsVolume()).toBe("60");
  });

  it("written over two of the user's points names them on its card, and the card's Undo takes it back", async () => {
    const usersPoints = [
      { tick: 2 * BAR, value: 0.6 },
      { tick: 3 * BAR + 960, value: 0.7 },
    ];
    const withTheUsersCurve = { ...project, tracks: project.tracks.map((t) => ({ ...t, volumeCurve: usersPoints })) };
    const bridge = createFakeBridge(withTheUsersCurve);
    const provider = createScriptedProvider(asks(curveCall("c1", "Synth", "volume", [{ at: "2", value: 0, bend: 0 }, { at: "5", value: 100, bend: 0 }])), says("A rise over bars 2 to 4."));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();

    await askClaude(user, "rise from bar 2 to bar 5", "A rise over bars 2 to 4.");
    const shown = await card();
    expect(within(shown).getByText('Volume curve on "Synth": 0% at 2.1.000 → 100% at 5.1.000, in place of 60% at 3.1.000 and 70% at 4.2.000')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
  });
});

describe("a ramp Claude bends", () => {
  const fadesTheSynthInGently: Script[] = [
    asks(curveCall("c1", "Synth", "volume", [
      { at: "1", value: 0, bend: -50 },
      { at: "5", value: 80, bend: 0 },
    ])),
    says("The synth fades in slowly, starting gently."),
  ];

  it("reaches the core with its bend, and the slider follows the bend as the song plays", async () => {
    const { bridge, user } = await renderApp(fadesTheSynthInGently);

    await askClaude(user, "a slow fade-in on the synth that starts gently", "The synth fades in slowly, starting gently.");

    expect(bridge.trackChanges).toEqual([
      { type: "setCurve", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "1", value: 0, bend: -50 }, { at: "5", value: 80, bend: 0 }] },
    ]);
    const shownAt = async (tick: number) => {
      await act(async () => bridge.emitPlayhead(tick));
      return Number(volumeSlider().getAttribute("aria-valuenow"));
    };
    expect([await shownAt(0), await shownAt(2 * BAR), await shownAt(4 * BAR)]).toEqual([0, 11, 80]);
  });

  it("has a card that says the ramp is bent, and the card's Undo takes it back", async () => {
    const { bridge, user } = await renderApp(fadesTheSynthInGently);

    await askClaude(user, "a slow fade-in on the synth that starts gently", "The synth fades in slowly, starting gently.");
    const shown = await card();
    expect(within(shown).getByText('Volume curve on "Synth": 0% at 1.1.000 (ramp bent down 50%) → 80% at 5.1.000')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    await waitFor(() => expect(volumeSlider().getAttribute("aria-readonly")).toBeNull());
  });

  it("is bent with change_point given the point as it is, then with its new bend", async () => {
    const { bridge, user } = await renderApp([
      ...fadesTheSynthIn,
      asks(pointCall("c2", [{ at: "1", value: 0, bend: 0 }, { at: "1", value: 0, bend: 40 }])),
      says("The fade now rises early."),
    ]);
    await askClaude(user, "fade the synth in over bars 1 to 4", "The synth fades in over bars 1 to 4.");

    await askClaude(user, "make it rise early", "The fade now rises early.");

    expect(bridge.trackChanges.at(-1)).toEqual({ type: "changePoint", track: "Synth", setting: "volume", to: "", place: 0, points: [{ at: "1", value: 0, bend: 0 }, { at: "1", value: 0, bend: 40 }] });
    expect(screen.getByText('Volume curve on "Synth": bent the ramp from 0% at 1.1.000 up 40%')).toBeTruthy();
  });
});

describe("the system prompt", () => {
  const automation = () => SYSTEM_PROMPT.split("\n").find((line) => line.startsWith("Automation:")) ?? "";
  const WORDS_IT_HAD_BEFORE_BEATS_AND_JUMPS = 347;

  it("says what can be automated, and with which operation", () => {
    expect(automation()).toContain(
      "Automation: a track's volume and pan, each send's amount, the master volume and an effect's knobs can each follow a curve over the song, which change_track writes; nothing else can be automated",
    );
    expect(automation()).toContain("its own value is not heard, so setting it any other way (mix_track, set_pan, set_send, set_project, set_plugin_controls) changes nothing there");
  });

  it("covers beats, jumps and single points, with a jump among its examples, in fewer words than before", () => {
    expect(automation()).toContain('A point is at a moment, bar.beat.tick as <project_context> gives it ("3.2" is bar 3\'s second beat)');
    expect(automation()).toContain("Two points at one moment are an instant jump.");
    expect(automation()).toContain("change_point moves or deletes one point.");
    expect(automation()).toContain("so one point adds it");
    expect(automation()).toContain("a cut from silence to full at bar 9 is 0 and 100, both at 9");
    expect(automation()).toContain("A point's bend, -100 to 100, bows the ramp to the next point above the straight line (over 0) or under it (below 0)");
    expect(automation()).toContain("so give a moved point's bend again to keep it");
    expect(automation()).toContain("one that starts gently has bend -50 at 1");
    expect(automation().split(/\s+/).length).toBeLessThan(WORDS_IT_HAD_BEFORE_BEATS_AND_JUMPS);
  });
});
