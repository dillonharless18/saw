import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import { AUDIO, type TrackView } from "./bridge";
import { askClaudeAndLeaveTheBox } from "./testing/askClaude";
import { answerDiscardPrompt, discardPrompt, findDiscardPrompt, stillOpen, WROTE, writeCall } from "./testing/discardPrompt";
import { createFakeBridge } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { low, project, ref, useFixedRollSize } from "./testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "./testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const vocals: TrackView = { ...project.tracks[0], id: 7, name: "Vocals", sound: AUDIO, clips: [] };

async function renderApp({ open = project, savedAs = "Song" as string | null, scripts = [] as Script[] } = {}) {
  const bridge = createFakeBridge(open);
  bridge.savedAs = savedAs;
  bridge.nextProposal = { range: { startTick: 0, endTick: 3_840 }, removed: [ref(low)], added: [] };
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  const importAudio = () => act(async () => bridge.chooseFromFileMenu("importAudio"));
  return { bridge, importAudio, user: userEvent.setup() };
}

const saveFirst = () => screen.queryByRole("alertdialog", { name: "Save the project first?" });
const findSaveFirst = () => screen.findByRole("alertdialog", { name: "Save the project first?" });
const imported = (bridge: Fake) => bridge.importAudioCalls;

describe("Import Audio… from the File menu", () => {
  it("opens the file panel in a saved project and imports what was picked onto a new audio track at the playhead's bar", async () => {
    const { bridge, importAudio } = await renderApp();

    await importAudio();

    expect(bridge.pickAudioCalls).toBe(1);
    expect(imported(bridge)).toEqual([{ pick: 1, trackId: null, bar: 1 }]);
    expect(saveFirst()).toBeNull();
  });

  it("imports onto the audio track the editor shows", async () => {
    const { bridge, importAudio, user } = await renderApp({ open: { ...project, tracks: [...project.tracks, vocals] } });
    await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: "Vocals" }));

    await importAudio();

    expect(imported(bridge)).toEqual([{ pick: 1, trackId: 7, bar: 1 }]);
  });

  it("imports nothing when the user closes the file panel", async () => {
    const { bridge, importAudio } = await renderApp();
    bridge.pickedInAudioPanel = null;

    await importAudio();

    expect(bridge.pickAudioCalls).toBe(1);
    expect(imported(bridge)).toEqual([]);
  });

  it("says so when the file cannot be imported", async () => {
    const { bridge, importAudio } = await renderApp();
    bridge.refusePickAudio = "Could not import “notes.wav”: it is not a WAV file SAW can read";

    await importAudio();

    expect((await screen.findByRole("alert")).textContent).toContain("Could not import");
    expect(imported(bridge)).toEqual([]);
  });
});

describe("Import Audio… in a project never saved", () => {
  it("asks to save first, and Cancel opens no panel and imports nothing", async () => {
    const { bridge, importAudio, user } = await renderApp({ savedAs: null });

    await importAudio();
    await user.click(within(await findSaveFirst()).getByRole("button", { name: "Cancel" }));

    expect(saveFirst()).toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.pickAudioCalls).toBe(0);
    expect(imported(bridge)).toEqual([]);
  });

  it("asks to save first, and Escape cancels as Cancel does", async () => {
    const { bridge, importAudio, user } = await renderApp({ savedAs: null });

    await importAudio();
    await findSaveFirst();
    await user.keyboard("{Escape}");

    expect(saveFirst()).toBeNull();
    expect(bridge.saveCalls).toEqual([]);
    expect(bridge.pickAudioCalls).toBe(0);
    expect(imported(bridge)).toEqual([]);
  });

  it("saves on Save…, then opens the panel and imports", async () => {
    const { bridge, importAudio, user } = await renderApp({ savedAs: null });

    await importAudio();
    await user.click(within(await findSaveFirst()).getByRole("button", { name: "Save…" }));

    expect(bridge.saveCalls).toEqual([false]);
    expect(bridge.pickAudioCalls).toBe(1);
    expect(imported(bridge)).toEqual([{ pick: 1, trackId: null, bar: 1 }]);
  });

  it("imports nothing when the save panel is closed", async () => {
    const { bridge, importAudio, user } = await renderApp({ savedAs: null });
    bridge.nameInSavePanel = null;

    await importAudio();
    await user.click(within(await findSaveFirst()).getByRole("button", { name: "Save…" }));

    expect(bridge.pickAudioCalls).toBe(0);
    expect(imported(bridge)).toEqual([]);
  });
});

describe("Import Audio… with a proposal open", () => {
  const proposes: Script[] = [asks(writeCall("w1")), says(WROTE)];

  async function withAProposalOpen() {
    const app = await renderApp({ scripts: proposes });
    await askClaudeAndLeaveTheBox(app.user, "make this busier", WROTE);
    const card = screen.getAllByRole("group", { name: "Proposed change" }).at(-1) as HTMLElement;
    return { ...app, card };
  }

  it("asks to discard the proposal first, and Cancel imports nothing and leaves it open", async () => {
    const { bridge, card, importAudio, user } = await withAProposalOpen();

    await importAudio();
    await answerDiscardPrompt(user, "Cancel");

    expect(bridge.wouldSetAsideCalls).toEqual([{ type: "importAudio", pick: 1, trackId: null, bar: 1 }]);
    expect(imported(bridge)).toEqual([]);
    expect(stillOpen(card)).toBe(true);
  });

  it("imports on Discard proposal, and the proposal's card offers Bring back", async () => {
    const { bridge, card, importAudio, user } = await withAProposalOpen();

    await importAudio();
    expect(await findDiscardPrompt()).toBeTruthy();
    await answerDiscardPrompt(user, "Discard proposal");

    expect(imported(bridge)).toEqual([{ pick: 1, trackId: null, bar: 1 }]);
    expect(await within(card).findByText("Set aside by an edit")).toBeTruthy();
    expect(within(card).getByRole("button", { name: "Bring back" })).toBeTruthy();
    expect(discardPrompt()).toBeNull();
  });
});

