import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import type { ToolCall } from "./model/provider";
import { askClaude } from "./testing/askClaude";
import { createFakeBridge, FAKE_BARS_COUNTED_AFRESH, settingsAsked } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const EIGHT_BARS_OF_FOUR_FOUR: ProjectView = { ...project, lengthBars: 8, lengthTicks: 8 * 3_840 };

async function renderApp(open: ProjectView = EIGHT_BARS_OF_FOUR_FOUR, scripts: Script[] = []) {
  const bridge = createFakeBridge(open);
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const picker = () => screen.getByLabelText("Time signature") as HTMLSelectElement;
const bars = () => (screen.getByLabelText("Bars") as HTMLInputElement).value;

describe("the Time signature picker", () => {
  it("shows the song's signature and offers the ones a new project offers", async () => {
    await renderApp();
    expect(picker().value).toBe("4/4");
    expect([...picker().options].map((option) => option.value)).toEqual(["4/4", "3/4", "2/4", "5/4", "6/8", "12/8"]);
  });

  it("changes the signature as one edit, and the bars are counted afresh", async () => {
    const { bridge, user } = await renderApp();

    await user.selectOptions(picker(), "3/4");

    expect(bridge.commands).toEqual([{ type: "setTimeSignature", timeSignature: { numerator: 3, denominator: 4 } }]);
    await waitFor(() => expect([picker().value, bars()]).toEqual(["3/4", "11"]));
    expect(document.activeElement).not.toBe(picker());
  });

  it("keeps a signature the list does not offer among its choices", async () => {
    await renderApp({ ...EIGHT_BARS_OF_FOUR_FOUR, timeSignature: { numerator: 7, denominator: 8 }, ticksPerBeat: 480, ticksPerBar: 3_360 });
    expect(picker().value).toBe("7/8");
    expect([...picker().options].map((option) => option.value).at(-1)).toBe("7/8");
  });
});

describe("a time signature Claude sets", () => {
  const intoThreeFour: ToolCall = {
    id: "t1",
    name: "set_project",
    input: { time_signature: "3/4", length_bars: 0, cycle_start_bar: 0, cycle_end_bar: 0, tempo_bpm: 0 },
  };
  const waltz: Script[] = [asks(intoThreeFour), says("It's in 3/4 now.")];

  it("takes effect at once, shows in the picker, and a card says what changed and that nothing moved", async () => {
    const { bridge, provider, user } = await renderApp(EIGHT_BARS_OF_FOUR_FOUR, waltz);

    await askClaude(user, "make it a waltz", "It's in 3/4 now.");

    expect(bridge.settingsCalls).toEqual([settingsAsked({ timeSignature: { numerator: 3, denominator: 4 } })]);
    await waitFor(() => expect([picker().value, bars()]).toEqual(["3/4", "11"]));
    const card = await screen.findByRole("group", { name: "Project changed" });
    expect(within(card).getByText("Time signature 4/4 → 3/4")).toBeTruthy();
    expect(within(card).getByText(FAKE_BARS_COUNTED_AFRESH)).toBeTruthy();
    const offered = offeredTool(provider.requests[0], "set_project").inputSchema as { properties: { time_signature: { enum: string[] } } };
    expect(offered.properties.time_signature.enum).toEqual(["4/4", "3/4", "2/4", "5/4", "6/8", "12/8", "unchanged"]);
  });
});
