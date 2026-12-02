import { cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { NamedProject, ProjectView } from "../bridge";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { shownName } from "../testing/projectTitle";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const SONG = "Song";
const UNDO = "{Meta>}z{/Meta}";
const REDO = "{Meta>}{Shift>}z{/Shift}{/Meta}";
const SAVE = "{Meta>}s{/Meta}";
const OPEN = "{Meta>}o{/Meta}";
const ACCEPT_STEP = 1;
const ASKED = "rewrite bar 1";
const REWROTE = "I rewrote bar 1.";

const writeCall: ToolCall = {
  id: "w1",
  name: "write_notes",
  input: { track: "Synth", start_bar: 1, end_bar: 1, notes: "1.1.000 D3 1/8 v100", summary: "A test change." },
};

const stepsDone = (doneSteps: number[], redoStep: number | null = null): ProjectView => ({ ...project, doneSteps, redoStep });

async function acceptedAProposal() {
  const bridge = createFakeBridge(project);
  bridge.savedAs = SONG;
  const accept = bridge.respondAccept;
  bridge.respondAccept = () => ({ ...accept(), project: stepsDone([ACCEPT_STEP]) });
  const provider = createScriptedProvider(asks(writeCall), says(REWROTE));
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const user = userEvent.setup();
  await askClaude(user, ASKED, REWROTE);
  await user.click(screen.getByRole("button", { name: "Accept" }));
  await waitFor(() => expect(card().textContent).toContain("Accepted"));
  return { bridge, user };
}

const card = () => screen.getByRole("group", { name: "Proposed change" });

async function historyMovesTo(bridge: Fake, user: ReturnType<typeof userEvent.setup>, keys: string, after: ProjectView) {
  bridge.respondHistory = () => ({ project: after, notes: [] });
  await user.click(screen.getByLabelText("Piano roll"));
  await user.keyboard(keys);
}

async function editsBars(bridge: Fake, user: ReturnType<typeof userEvent.setup>, bars: number, after: ProjectView) {
  bridge.respond = () => ({ project: { ...after, lengthBars: bars }, notes: [] });
  const field = screen.getByLabelText("Bars");
  await user.clear(field);
  await user.type(field, `${bars}{Enter}`);
}

describe("an accepted proposal's card while its change is undone", () => {
  it("reads Undone after an undo, and Accepted again after a redo", async () => {
    const { bridge, user } = await acceptedAProposal();

    await historyMovesTo(bridge, user, UNDO, stepsDone([], ACCEPT_STEP));
    await waitFor(() => expect(card().textContent).toContain("Undone · ⇧⌘Z brings it back"));
    expect(card().textContent).not.toContain("Accepted");
    expect(card().className).toContain("is-undone");

    await historyMovesTo(bridge, user, REDO, stepsDone([ACCEPT_STEP]));
    await waitFor(() => expect(card().textContent).toContain("Accepted"));
    expect(card().textContent).not.toContain("Undone");
  });

  it("reads Undone when undo goes back past it by several steps", async () => {
    const { bridge, user } = await acceptedAProposal();
    await editsBars(bridge, user, 4, stepsDone([ACCEPT_STEP, 2]));
    await editsBars(bridge, user, 6, stepsDone([ACCEPT_STEP, 2, 3]));
    expect(card().textContent).toContain("Accepted");

    await historyMovesTo(bridge, user, UNDO, stepsDone([ACCEPT_STEP, 2], 3));
    await historyMovesTo(bridge, user, UNDO, stepsDone([ACCEPT_STEP], 2));
    expect(card().textContent).toContain("Accepted");
    await historyMovesTo(bridge, user, UNDO, stepsDone([], ACCEPT_STEP));

    await waitFor(() => expect(card().textContent).toContain("Undone"));
    expect(card().textContent).not.toContain("Accepted");
  });

  it("reads Undone once it can no longer be redone", async () => {
    const { bridge, user } = await acceptedAProposal();
    await historyMovesTo(bridge, user, UNDO, stepsDone([], ACCEPT_STEP));
    await editsBars(bridge, user, 4, stepsDone([2]));

    await waitFor(() => expect(within(card()).getByText("Undone")).toBeTruthy());
  });

  it("is saved as undone, and reads Undone when the project is opened again", async () => {
    const { bridge, user } = await acceptedAProposal();
    await historyMovesTo(bridge, user, UNDO, stepsDone([], ACCEPT_STEP));
    await waitFor(() => expect(card().textContent).toContain("Undone"));

    await user.keyboard(SAVE);
    await waitFor(() =>
      expect(bridge.chats[SONG][1].proposal).toEqual({ outcome: "accepted", variation: null, added: 0, undone: true, tracks: [] }),
    );
    const other: NamedProject = { name: "Waltz", project: { ...project, tempoBpm: 95 } };
    bridge.pickedInOpenPanel = other;
    await user.keyboard(OPEN);
    await waitFor(() => expect(shownName()).toBe("Waltz"));
    bridge.pickedInOpenPanel = { name: SONG, project };
    await user.keyboard(OPEN);
    await waitFor(() => expect(shownName()).toBe(SONG));

    await screen.findByText(REWROTE);
    expect(card().textContent).toContain("Undone");
    expect(card().textContent).not.toContain("Accepted");
  });
});
