import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { blocksInTheStrip } from "../testing/clipStrip";
import { clipOverBars, createFakeBridge, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const BAR = project.ticksPerBar;
const VERSE = 1;
const FILL = 2;
const BARS = 4;
const fourBars = { ...project, lengthBars: BARS, lengthTicks: BARS * BAR, cycleRange: { startTick: 0, endTick: BARS * BAR } };
const verseAndFill: ProjectView = {
  ...fourBars,
  tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(FILL, "Verse", 3, 2, BAR)] })],
};
const REFUSAL = "a clip needs a name";

const nameBox = () => screen.queryByRole("textbox", { name: "Clip name" });

async function renderApp(start: ProjectView = verseAndFill) {
  const bridge = createFakeBridge(start);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

async function openTheNameBoxOf(user: ReturnType<typeof userEvent.setup>, block: number) {
  await user.dblClick(blocksInTheStrip()[block]);
  const box = nameBox();
  if (!box) throw new Error("no name box opened");
  return box;
}

describe("renaming a clip by hand", () => {
  it("opens a name box holding the clip's name on a double-click, and Enter sends one rename of that clip", async () => {
    const { bridge, user } = await renderApp();

    const box = await openTheNameBoxOf(user, 1);
    expect((box as HTMLInputElement).value).toBe("Verse");
    await user.clear(box);
    await user.type(box, "Fill{Enter}");

    expect(bridge.commands).toEqual([{ type: "renameClip", clipId: FILL, name: "Fill" }]);
    await waitFor(() => expect(nameBox()).toBeNull());
  });

  it("marks the block being renamed, which the double-click also selected, and no other", async () => {
    const { user } = await renderApp();

    await openTheNameBoxOf(user, 1);

    expect(blocksInTheStrip().map((block) => block.className)).toEqual(["clip-block", "clip-block is-selected is-renaming"]);
  });

  it("sends nothing on Escape, and closes the box", async () => {
    const { bridge, user } = await renderApp();

    const box = await openTheNameBoxOf(user, 0);
    await user.clear(box);
    await user.type(box, "Fill{Escape}");

    expect(bridge.commands).toEqual([]);
    await waitFor(() => expect(nameBox()).toBeNull());
    expect(blocksInTheStrip()[0].textContent).toBe("Verse");
  });

  it("sends nothing for the name the clip has, even with spaces around it", async () => {
    const { bridge, user } = await renderApp();

    const box = await openTheNameBoxOf(user, 0);
    await user.type(box, "{End}  {Enter}");

    expect(bridge.commands).toEqual([]);
    await waitFor(() => expect(nameBox()).toBeNull());
  });

  it("says why when the core refuses the name, and keeps the box open", async () => {
    const { bridge, user } = await renderApp();
    bridge.respond = () => {
      throw REFUSAL;
    };

    const box = await openTheNameBoxOf(user, 0);
    await user.clear(box);
    await user.type(box, "{Enter}");

    expect(await screen.findByText(`Could not rename the clip: ${REFUSAL}`)).toBeTruthy();
    expect(bridge.commands).toEqual([{ type: "renameClip", clipId: VERSE, name: "" }]);
    expect(nameBox()).not.toBeNull();
  });

  it("draws the name the core answers with on the block", async () => {
    const { bridge, user } = await renderApp();
    const renamed: ProjectView = {
      ...verseAndFill,
      tracks: [track(1, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(FILL, "Fill", 3, 2, BAR)] })],
      doneSteps: [1],
    };
    bridge.respond = () => ({ project: renamed, notes: [] });

    const box = await openTheNameBoxOf(user, 1);
    await user.clear(box);
    await user.type(box, "Fill{Enter}");

    await waitFor(() => expect(blocksInTheStrip().map((each) => each.textContent)).toEqual(["Verse", "Fill"]));
  });
});
