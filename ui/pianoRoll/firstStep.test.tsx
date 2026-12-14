import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge, emptyProject } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { declares } from "../testing/themeRules";
import { addNoteByHand, GUTTER, low, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";
import { FIRST_STEP_HINT } from "./firstStep";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const withANote: ProjectView = { ...emptyProject, notes: [low] };
const hint = () => screen.queryByText(FIRST_STEP_HINT);

async function renderEmptyProject() {
  const bridge = createFakeBridge(emptyProject);
  bridge.respond = () => ({ project: withANote, notes: [] });
  const canvas = await renderLoaded(<App bridge={bridge} />);
  return { bridge, canvas };
}

describe("the first step in an empty piano roll", () => {
  it("a new project shows the hint in the empty grid", async () => {
    await renderEmptyProject();

    expect(hint()).toBeTruthy();
  });

  it("never takes a click: the pointer goes through it to the grid", async () => {
    await renderEmptyProject();

    expect(hint()?.closest(".first-step")).toBeTruthy();
    expect(declares(".first-step", "pointer-events", "none")).toBe(true);
  });

  it("goes once a note is drawn", async () => {
    const { canvas } = await renderEmptyProject();

    await addNoteByHand(canvas, { clientX: GUTTER + 250, clientY: 230 });

    expect(hint()).toBeNull();
  });

  it("goes once a recorded take lands", async () => {
    const { bridge } = await renderEmptyProject();

    await act(async () => bridge.emitRecorded({ project: withANote, leftOut: "" }));

    expect(hint()).toBeNull();
  });

  it("hides while Claude's proposal adds notes, and stays gone once it is accepted", async () => {
    const bridge = createFakeBridge(emptyProject);
    bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [], added: [{ pitch: 50, startTick: 0, durationTicks: 960, velocity: 100 }] };
    bridge.respondAccept = () => ({ project: withANote, notes: [], accepted: true, variation: null, tracks: [] });
    const writesANote = asks({
      id: "w1",
      name: "write_notes",
      input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/4 v100", summary: "A first note." },
    });
    const provider = createScriptedProvider(writesANote, says("Here is a first note."));
    await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();

    await askClaude(user, "start me off", "Here is a first note.");
    const card = screen.getByRole("group", { name: "Proposed change" });
    expect(hint()).toBeNull();

    await user.click(within(proposalBar()).getByRole("button", { name: "Accept" }));
    await within(card).findByText(/Accepted/);
    expect(hint()).toBeNull();
  });

  it("is not shown in a project whose track has notes", async () => {
    await renderLoaded(<App bridge={createFakeBridge(withANote)} />);

    expect(hint()).toBeNull();
  });
});
