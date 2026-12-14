import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { ProjectView } from "./bridge";
import { createFakeBridge } from "./testing/fakeBridge";
import { shownAsEdited, untilShownAsEdited } from "./testing/projectTitle";
import { renderLoaded } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const SIXTEENTH = 240;
const EIGHTH = 480;
const OPEN = "{Meta>}o{/Meta}";

async function renderApp(open: ProjectView = project) {
  const bridge = createFakeBridge(open);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const gridShown = () => Number((screen.getByLabelText("Grid") as HTMLSelectElement).value);

describe("the Grid kept with the project", () => {
  it("shows the Grid the project was saved with", async () => {
    await renderApp({ ...project, gridTicks: EIGHTH });
    expect(gridShown()).toBe(EIGHTH);
  });

  it("is sent to the project when picked, and marks it unsaved", async () => {
    const { bridge, user } = await renderApp();
    expect([gridShown(), shownAsEdited()]).toEqual([SIXTEENTH, false]);

    await user.selectOptions(screen.getByLabelText("Grid"), String(EIGHTH));

    expect(bridge.gridCalls).toEqual([EIGHTH]);
    await untilShownAsEdited();
    expect(gridShown()).toBe(EIGHTH);
  });

  it("follows the project opened, from 1/8 to the 1/16 of a project saved before the Grid was kept", async () => {
    const { bridge, user } = await renderApp({ ...project, gridTicks: EIGHTH });
    bridge.pickedInOpenPanel = { name: "Older Song", project: { ...project, gridTicks: SIXTEENTH } };

    await user.keyboard(OPEN);

    await waitFor(() => expect(gridShown()).toBe(SIXTEENTH));
  });

  it("stays as it was and says so when the project refuses it", async () => {
    const { bridge, user } = await renderApp();
    bridge.setGrid = () => Promise.reject("the session is busy");

    await user.selectOptions(screen.getByLabelText("Grid"), String(EIGHTH));

    expect(await screen.findByText("Could not change the Grid: the session is busy")).toBeTruthy();
    expect(gridShown()).toBe(SIXTEENTH);
  });
});
