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

const curveCall = (id: string, track: string, setting: CurveSetting, points: PointAsked[]): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "set_curve", track, name: "", sound: "none", amount: 0, setting, points },
});

const fadesTheSynthIn: Script[] = [
  asks(curveCall("c1", "Synth", "volume", [
    { bar: 1, value: 0 },
    { bar: 5, value: 80 },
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
      { type: "setCurve", track: "Synth", setting: "volume", points: [{ bar: 1, value: 0 }, { bar: 5, value: 80 }] },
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
    expect(within(shown).getByText('Volume curve on "Synth": 0% at bar 1 → 80% at bar 5')).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: 'Done: Volume curve on "Synth": 0% at bar 1 → 80% at bar 5.', isError: false }],
    });

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    await waitFor(() => expect(volumeSlider().getAttribute("aria-readonly")).toBeNull());
    expect(within(await card()).getByText(/Undone/)).toBeTruthy();
  });

  it("is cleared with no points, with a card", async () => {
    const { user } = await renderApp([
      asks(curveCall("c1", "Synth", "volume", [{ bar: 1, value: 0 }, { bar: 5, value: 80 }])),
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
      asks(curveCall("c1", "Synth", "volume", [{ bar: 1, value: 0 }, { bar: 5, value: 120 }])),
      asks(curveCall("c2", "Choir", "volume", [{ bar: 1, value: 0 }])),
      says("I couldn't do either."),
    ]);

    await askClaude(user, "fade the choir in", "I couldn't do either.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [
        { callId: "c1", content: "nothing was changed: a volume curve's values are whole numbers from 0 to 100 (got 120 at bar 5)", isError: true },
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

describe("the system prompt", () => {
  it("says what can be automated, and with which operation", () => {
    expect(SYSTEM_PROMPT).toContain(
      "Automation: a track's volume, pan and reverb send, and the master volume, can each change over the song along a curve, which change_track's set_curve writes and clears.",
    );
    expect(SYSTEM_PROMPT).toContain("Nothing else can be automated");
    expect(SYSTEM_PROMPT).toContain("the setting's own value is not heard");
  });
});
