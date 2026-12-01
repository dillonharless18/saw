import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { EditCommand, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { answerDiscardPrompt, discardPrompt } from "../testing/discardPrompt";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { addNoteByHand, click, FIXED_ROLL_WIDTH, GUTTER, low, onLow, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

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
const NO_CLIP_IN_BAR_2 = '"Synth" has no clip at bar 2. Its clip is bar 1.';
const IN_BAR_2 = { clientX: GUTTER + ((FIXED_ROLL_WIDTH - GUTTER) * 3) / 4, clientY: 200 };

const blocks = () => within(screen.getByRole("list", { name: "Clips" })).queryAllByRole("listitem");
const block = (name: string) => blocks().find((each) => each.getAttribute("aria-label")?.startsWith(`${name},`)) as HTMLElement;

async function pressBlock(name: string) {
  await act(async () => {
    fireEvent.mouseDown(block(name), { button: 0 });
    fireEvent.mouseUp(block(name), { button: 0 });
  });
}

const deletesSent = (bridge: ReturnType<typeof createFakeBridge>) => bridge.commands.filter((command: EditCommand) => command.type === "deleteClip");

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

    expect(blocks().map((each) => each.getAttribute("aria-label")?.split(",")[0])).toEqual(["Verse"]);
    expect(blocks().map((each) => each.getAttribute("aria-current"))).toEqual([null]);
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

describe("adding a note in bars with no clip", () => {
  it("says which bars have no clip and where the track's clips are, in the core's words", async () => {
    const { bridge, canvas } = await renderApp(outroGone);
    bridge.respond = () => {
      throw NO_CLIP_IN_BAR_2;
    };

    await addNoteByHand(canvas, IN_BAR_2);

    expect(bridge.commands.map((command) => command.type)).toEqual(["addNote"]);
    expect(await screen.findByText(`Could not add the note: ${NO_CLIP_IN_BAR_2}`)).toBeTruthy();
  });
});

const write: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", variation: "", extend: false },
};
const proposes: Script[] = [asks(write), says("I wrote bar 1.")];

describe("deleting a clip by hand with a proposal open", () => {
  it("asks first, and on Cancel sends nothing and leaves the proposal open", async () => {
    const { bridge, user } = await renderApp(twoClips, proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");
    const card = screen.getByRole("group", { name: "Proposed change" });
    await pressBlock("Outro");

    await pressKey("Delete");
    await answerDiscardPrompt(user, "Cancel");

    expect(discardPrompt()).toBeNull();
    expect(deletesSent(bridge)).toEqual([]);
    expect(within(card).getByRole("button", { name: "Accept" })).toBeTruthy();
    expect(blocks()).toHaveLength(2);
  });

  it("sends the delete through the gate on Discard proposal, and the proposal the core sets aside offers Bring back on its card", async () => {
    const { bridge, user } = await renderApp(twoClips, proposes);
    await askClaude(user, "write bar 1", "I wrote bar 1.");
    const card = screen.getByRole("group", { name: "Proposed change" });
    bridge.respond = () => {
      bridge.setOpenProposalAside("handEdit");
      return { project: outroGone, notes: [] };
    };
    await pressBlock("Outro");

    await pressKey("Delete");
    await answerDiscardPrompt(user, "Discard proposal");

    expect(deletesSent(bridge)).toEqual([{ type: "deleteClip", clipId: OUTRO }]);
    expect(await within(card).findByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(within(card).getByText("Set aside by an edit")).toBeTruthy();
  });
});
