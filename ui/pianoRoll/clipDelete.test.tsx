import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { expectSetAsideByAnEdit, openBarOneProposal, PROPOSES_BAR_1, respondSettingTheProposalAside } from "../testing/barOneProposal";
import { blocksInTheStrip, pressBlock } from "../testing/clipStrip";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, low, onLow, pressKey, project, ref, sentOfType, useFixedRollSize } from "../testing/rollFixture";
import { createScriptedProvider, type Script } from "../testing/scriptedProvider";
import { proposalBar } from "../testing/proposalBar";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const VERSE = 1;
const OUTRO = 2;
const twoClips: ProjectView = {
  ...project,
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR), clipOverBars(OUTRO, "Outro", 2, 1, BAR)] })],
};
const outroGone: ProjectView = { ...twoClips, tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 1, BAR)] })], doneSteps: [1] };
const REFUSED = "there is no clip 2";

async function renderApp(start: ProjectView = twoClips, scripts: Script[] = []) {
  const bridge = createFakeBridge(start);
  const provider = createScriptedProvider(...scripts);
  const canvas = await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, canvas, user: userEvent.setup() };
}

describe("deleting a clip by hand", () => {
  it.each(["Delete", "Backspace"])("sends one delete of the selected clip on %s", async (key) => {
    const { bridge } = await renderApp();
    await pressBlock("Outro");

    await pressKey(key);

    expect(bridge.commands).toEqual([{ type: "deleteClip", clipId: OUTRO }]);
    expect(bridge.batches).toEqual([]);
  });

  it("deletes the notes instead once a note is clicked after the clip", async () => {
    const { bridge, canvas } = await renderApp();
    await pressBlock("Verse");
    await click(canvas, onLow);

    await pressKey("Delete");

    expect(bridge.commands).toEqual([{ type: "deleteNotes", notes: [ref(low)] }]);
  });

  it("draws only the clips the core answers with, and selects none", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => ({ project: outroGone, notes: [] });
    await pressBlock("Outro");

    await pressKey("Delete");

    expect(blocksInTheStrip().map((each) => each.getAttribute("aria-label")?.split(",")[0])).toEqual(["Verse"]);
    expect(blocksInTheStrip().map((each) => each.getAttribute("aria-current"))).toEqual([null]);
  });

  it("says why when the core refuses the delete", async () => {
    const { bridge } = await renderApp();
    bridge.respond = () => {
      throw REFUSED;
    };
    await pressBlock("Outro");

    await pressKey("Delete");

    expect(await screen.findByText(`Could not delete the clip: ${REFUSED}`)).toBeTruthy();
  });
});

describe("deleting a clip by hand with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(twoClips, PROPOSES_BAR_1);
    await openBarOneProposal(user);
    await pressBlock("Outro");

    await pressKey("Delete");
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(sentOfType(bridge, "deleteClip")).toEqual([]);
    expect(within(proposalBar()).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blocksInTheStrip()).toHaveLength(2);
  });

  it("sends the delete through the gate on Discard proposal, and the proposal the core sets aside offers Bring back on its card", async () => {
    const { bridge, user } = await renderApp(twoClips, PROPOSES_BAR_1);
    const card = await openBarOneProposal(user);
    respondSettingTheProposalAside(bridge, outroGone);
    await pressBlock("Outro");

    await pressKey("Delete");
    await answerDiscardPrompt(user, "Discard proposal");

    expect(sentOfType(bridge, "deleteClip")).toEqual([{ type: "deleteClip", clipId: OUTRO }]);
    await expectSetAsideByAnEdit(card);
  });
});
