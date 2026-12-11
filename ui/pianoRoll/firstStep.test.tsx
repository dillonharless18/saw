import { act, cleanup, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { createFakeBridge, emptyProject } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { declares } from "../testing/themeRules";
import { addNoteByHand, GUTTER, low, useFixedRollSize } from "../testing/rollFixture";
import { FIRST_STEP_HINT } from "./firstStep";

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

  it("is not shown in a project whose track has notes", async () => {
    await renderLoaded(<App bridge={createFakeBridge(withANote)} />);

    expect(hint()).toBeNull();
  });
});
