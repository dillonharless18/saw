import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { changeClipTool, transformNotesTool } from "../model/tools";
import { SYSTEM_PROMPT } from "./systemPrompt";
import { askClaude } from "../testing/askClaude";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const splitCall: ToolCall = { id: "c1", name: "change_clip", input: { operation: "split", track: "Synth", bar: 2 } };
const splits: Script[] = [asks(splitCall), says("I split the clip at bar 2.")];
const SPLIT_STEP = 1;
const REFUSAL = 'nothing was changed: the clip "Synth" on "Synth" starts at bar 1, so it cannot be split there. Split it at a bar from 2 to 2.';

async function renderApp(scripts: Script[] = splits, bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const card = () => screen.findByRole("group", { name: "Project changed" });

function bridgeSaying(lines: string[], step: number) {
  const bridge = createFakeBridge(project);
  bridge.respondClipChange = () => ({
    summary: `Done: ${lines.join("; ")}.`,
    changes: lines,
    step,
    project: { ...project, doneSteps: [step] },
  });
  return bridge;
}

async function expectEachLineShownAndToldToClaude(lines: string[], provider: ReturnType<typeof createScriptedProvider>, callId: string) {
  const shown = await card();
  for (const line of lines) expect(within(shown).getByText(line)).toBeTruthy();
  expect(provider.requests[1].messages.at(-1)).toEqual({
    role: "toolResults",
    results: [{ callId, content: `Done: ${lines.join("; ")}.`, isError: false }],
  });
}

describe("a clip Claude splits", () => {
  it("is split at once, with the 'Project changed' card under the reply saying what became of it", async () => {
    const { bridge, provider, user } = await renderApp();

    await askClaude(user, "cut the clip where the verse ends", "I split the clip at bar 2.");

    expect(bridge.clipChanges).toEqual([{ type: "split", track: "Synth", bar: 2 }]);
    const shown = await card();
    expect(within(shown).getByText('Split the clip on "Synth" at bar 2')).toBeTruthy();
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: 'Done: Split the clip on "Synth" at bar 2.', isError: false }],
    });
  });

  it("is undone by the card's Undo button", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "cut the clip where the verse ends", "I split the clip at bar 2.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([SPLIT_STEP]);
    expect(await within(await card()).findByText(/Undone/)).toBeTruthy();
  });

  it("is refused in the core's words, naming the bars, with no card", async () => {
    const bridge = createFakeBridge(project);
    bridge.refuseClipChange = REFUSAL;
    const refused: Script[] = [asks({ ...splitCall, input: { operation: "split", track: "Synth", bar: 1 } }), says("That bar starts the clip.")];
    const { provider, user } = await renderApp(refused, bridge);

    await askClaude(user, "split it at bar 1", "That bar starts the clip.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "c1", content: REFUSAL, isError: true }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });
});

const moveCall: ToolCall = { id: "m1", name: "change_clip", input: { operation: "move", track: "Synth", bar: 1, name: "", to_bar: 2 } };
const moves: Script[] = [asks(moveCall), says("I moved the clip to bar 2.")];
const MOVE_STEP = 1;
const MOVED_OVER_TWO_LINES = [
  'Moved "Chorus" on "Synth" from bars 9 to 16 to bars 3 to 10',
  'It cut "Intro" (bars 1 to 4) to bars 1 to 2; its 1 note in 3 to 4 is hidden, not deleted',
  'It took out "Fill" (bar 6) with its 2 notes',
];

describe("a clip Claude moves", () => {
  it("is moved at once, with the 'Project changed' card saying where it went, and undone by the card's Undo button", async () => {
    const { bridge, user } = await renderApp(moves);

    await askClaude(user, "move the clip to bar 2", "I moved the clip to bar 2.");

    expect(bridge.clipChanges).toEqual([{ type: "move", track: "Synth", bar: 1, toBar: 2, toTrack: null }]);
    const shown = await card();
    expect(within(shown).getByText('Moved the clip at bar 1 of "Synth" to bar 2')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([MOVE_STEP]);
  });

  it("shows a line on the card for each clip the move cut, and Claude is told them all", async () => {
    const { provider, user } = await renderApp(moves, bridgeSaying(MOVED_OVER_TWO_LINES, MOVE_STEP));

    await askClaude(user, "move the clip to bar 2", "I moved the clip to bar 2.");

    await expectEachLineShownAndToldToClaude(MOVED_OVER_TWO_LINES, provider, "m1");
  });
});

const duplicateCall: ToolCall = { id: "d1", name: "change_clip", input: { operation: "duplicate", track: "Synth", bar: 1, name: "", to_bar: 0 } };
const duplicates: Script[] = [asks(duplicateCall), says("I duplicated the clip.")];
const DUPLICATE_STEP = 1;
const DUPLICATED_OVER_ONE_LINES = [
  'Duplicated "Verse" on "Synth" to bars 5 to 8',
  'It trimmed "Chorus" to start at bar 9; its 2 notes in bars 7 to 8 are hidden',
];

describe("a clip Claude duplicates", () => {
  it("is copied at once, with the 'Project changed' card saying where the copy went, and undone by the card's Undo button", async () => {
    const { bridge, user } = await renderApp(duplicates);

    await askClaude(user, "repeat the verse", "I duplicated the clip.");

    expect(bridge.clipChanges).toEqual([{ type: "duplicate", track: "Synth", bar: 1, toBar: null, toTrack: null }]);
    const shown = await card();
    expect(within(shown).getByText('Duplicated the clip at bar 1 of "Synth" straight after it')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([DUPLICATE_STEP]);
  });

  it("shows a line on the card for each clip the copy cut, and Claude is told them all", async () => {
    const { provider, user } = await renderApp(duplicates, bridgeSaying(DUPLICATED_OVER_ONE_LINES, DUPLICATE_STEP));

    await askClaude(user, "repeat the verse", "I duplicated the clip.");

    await expectEachLineShownAndToldToClaude(DUPLICATED_OVER_ONE_LINES, provider, "d1");
  });
});

const createCall: ToolCall = {
  id: "n1",
  name: "change_clip",
  input: { operation: "create", track: "Keys", bar: 0, name: "Bridge", to_bar: 0, start_bar: 17, end_bar: 24 },
};
const creates: Script[] = [asks(createCall), says("I made an empty bridge on Keys.")];
const CREATE_STEP = 1;
const MADE_OVER_ONE_LINES = ['Made an empty clip "Bridge" on "Keys", bars 17 to 24', 'It trimmed "Outro" to start at bar 25; its 2 notes in bars 21 to 24 are hidden'];

describe("a clip Claude makes", () => {
  it("is made at once, with the 'Project changed' card saying where, and undone by the card's Undo button", async () => {
    const { bridge, user } = await renderApp(creates);

    await askClaude(user, "lay out an 8 bar bridge on keys from bar 17", "I made an empty bridge on Keys.");

    expect(bridge.clipChanges).toEqual([{ type: "create", track: "Keys", startBar: 17, endBar: 24, name: "Bridge" }]);
    const shown = await card();
    expect(within(shown).getByText('Made an empty clip "Bridge" on "Keys", bars 17 to 24')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([CREATE_STEP]);
  });

  it("shows a line on the card for each clip it cut, and Claude is told them all", async () => {
    const { provider, user } = await renderApp(creates, bridgeSaying(MADE_OVER_ONE_LINES, CREATE_STEP));

    await askClaude(user, "lay out an 8 bar bridge on keys from bar 17", "I made an empty bridge on Keys.");

    await expectEachLineShownAndToldToClaude(MADE_OVER_ONE_LINES, provider, "n1");
  });
});

const moveOperationWords = () => {
  const { spec } = transformNotesTool(createFakeBridge(), () => {}, () => []);
  return JSON.stringify(spec.inputSchema);
};

describe("what Claude is told about the clips it changes", () => {
  it("picks a clip by its track and any bar, and arranges before it proposes notes", () => {
    expect(SYSTEM_PROMPT).toContain("The change_clip tool splits a clip in two");
    expect(SYSTEM_PROMPT).toContain("Pick the clip by its track and any bar it plays in");
    expect(SYSTEM_PROMPT).toContain("so arrange the clips first and propose notes after");
  });

  it("moves a clip by whole bars, its notes going with it", () => {
    expect(SYSTEM_PROMPT).toContain("moves one along its track by whole bars, its notes going with it");
  });

  it("states that a moved clip cuts the clips it covers, says what it cut, and never cuts one to make room unasked", () => {
    expect(SYSTEM_PROMPT).toContain("clips on a track cut each other");
    expect(SYSTEM_PROMPT).toContain("shortens that one, whose notes in the bars it covers are hidden, not deleted");
    expect(SYSTEM_PROMPT).toContain("takes that one out, notes and all");
    expect(SYSTEM_PROMPT).toContain("A clip moved inside another splits that one around itself");
    expect(SYSTEM_PROMPT).toContain("the part after is a clip of its own with the same name, holding the notes from the moved clip's end on");
    expect(SYSTEM_PROMPT).toContain("A clip moved over the start of another trims that one to start where the moved clip ends");
    expect(SYSTEM_PROMPT).not.toContain("refused for now");
    expect(SYSTEM_PROMPT).toContain("tell the user what was cut");
    expect(SYSTEM_PROMPT).toContain("Never move a clip over another to make room for it unless the user asked for that");
    expect(SYSTEM_PROMPT).not.toContain("it must land in bars the track has no clip in");
  });

  it("tells Claude in the tool what a move cuts and to say so", () => {
    const { spec } = changeClipTool(createFakeBridge(), () => {});

    expect(spec.description).toContain("Moved over the end of another clip, it shortens that clip");
    expect(spec.description).toContain("landing inside another clip, it splits that clip around itself, the part after a clip of its own");
    expect(spec.description).toContain("moved over another clip's start, it trims that clip to start where the moved clip ends");
    expect(spec.description).not.toContain("a move over another clip's start is refused");
    expect(spec.description).toContain("say what was cut");
    expect(spec.description).toContain("Never move a clip over another to make room unless the user asked for that");
    expect(spec.description).not.toContain("a move onto another clip is refused");
  });

  it("duplicates a clip straight after it or to a bar, an independent copy that cuts what it lands on, only when asked", () => {
    expect(SYSTEM_PROMPT).toContain("It also duplicates a clip (duplicate): a copy with the same name and notes");
    expect(SYSTEM_PROMPT).toContain("straight after the clip when to_bar is 0");
    expect(SYSTEM_PROMPT).toContain("The copy is independent: changing its notes never changes the clip it was copied from, nor the other way round");
    expect(SYSTEM_PROMPT).toContain('Pasting a clip is a duplicate: "paste the chorus at bar 17" duplicates it with to_bar 17');
    expect(SYSTEM_PROMPT).toContain("a paste always names to_bar");
    expect(SYSTEM_PROMPT).toContain("A copy cuts the clips it lands on as a moved clip does");
    expect(SYSTEM_PROMPT).toContain("To copy a section across every track, use copy_bars, not duplicate");
    expect(SYSTEM_PROMPT).toContain("Split, rename, move, duplicate, resize, create, loop or unloop a clip only when the user asks for it");
  });

  it("loops a clip, saying that repeats follow its first bars and are changed through them, and that a clip landing on them shortens the loop", () => {
    expect(SYSTEM_PROMPT).toContain("It also loops a clip (loop): its repeats play the clip again and again up to the end of end_bar");
    expect(SYSTEM_PROMPT).toContain("a loop stops where the next clip on its track starts, which the card says");
    expect(SYSTEM_PROMPT).toContain("Repeats follow the clip's first bars: they are not notes of their own, so write those first bars to change every repeat");
    expect(SYSTEM_PROMPT).toContain("unloop it first (unloop) to change one repeat alone");
    expect(SYSTEM_PROMPT).toContain("A clip moved, made, resized or copied onto them shortens its loop to end where that clip starts, which the card says");
    expect(SYSTEM_PROMPT).toContain("moving that clip away again does not bring the repeats back");
    expect(SYSTEM_PROMPT).toContain("A copy of a looped clip loops too, and a duplicate with to_bar 0 lands after the repeats. A looped clip cannot be split: unloop it first.");
  });

  it("tells Claude in the tool what a loop does", () => {
    const { spec } = changeClipTool(createFakeBridge(), () => {});

    expect(spec.description).toContain("loop: repeat the clip a track plays in a bar up to the end of end_bar; a loop stops where the next clip on its track starts");
    expect(spec.description).toContain("so write the clip's own bars to change every repeat");
    expect(spec.description).toContain("A clip moved, made, resized or copied onto them shortens its loop to end where that clip starts, and the result says so");
    expect(spec.description).toContain("A looped clip cannot be split: unloop it first.");
    expect(spec.description).toContain("unloop: stop the clip's repeats. For loop and unloop, bar may be any bar the clip or its repeats play in.");
  });

  it("resizes a clip from either edge, saying that trimming hides notes, notes stay where they sound, and resizing cuts, only when asked", () => {
    expect(SYSTEM_PROMPT).toContain("It also resizes a clip (resize): start_bar is the clip's new first bar and end_bar its new last bar, 0 keeping that edge");
    expect(SYSTEM_PROMPT).toContain("Its notes stay on the bars and beats they sound at: resizing never moves a note.");
    expect(SYSTEM_PROMPT).toContain("Shortening a clip hides its notes past the new end, and starting it later hides its notes before the new start; they are not deleted");
    expect(SYSTEM_PROMPT).toContain("A clip lengthened over the start of another trims that one, a clip started earlier over the end of the previous one shortens that one");
    expect(SYSTEM_PROMPT).toContain("never resize a clip over another unless the user asked for that");
  });

  it("tells Claude in the tool what a resize changes", () => {
    const { spec } = changeClipTool(createFakeBridge(), () => {});
    const schema = JSON.stringify(spec.inputSchema);

    expect(spec.description).toContain("resize: move where the clip a track plays in a bar starts, ends, or both in one call");
    expect(spec.description).toContain("every note stays on the bar and beat it sounds at");
    expect(spec.description).toContain("starting it later hides its notes before the new start, not deleting them");
    expect(schema).toContain("For resize: the clip's new last bar, included, not before its first, or 0 to keep its end.");
    expect(schema).toContain("For resize: the clip's new first bar, not after its last, or 0 to keep its start.");
  });

  it("tells Claude in the tool what a duplicate makes and where", () => {
    const { spec } = changeClipTool(createFakeBridge(), () => {});
    const schema = JSON.stringify(spec.inputSchema);

    expect(spec.description).toContain("duplicate: copy the clip a track plays in a bar");
    expect(spec.description).toContain("an independent copy");
    expect(spec.description).toContain("or onto the track to_track names, on the same bars when to_bar is 0");
    expect(spec.description).toContain("copy_bars stays the tool for copying a section across every track");
    expect(schema).toContain("For duplicate: the copy's first bar, counted from 1, or 0 for straight after the clip, or for the same bars when to_track names another track.");
    expect(schema).toContain('For duplicate: the track the copy goes on, named the same way, or \\"\\" for its own track.');
  });

  it("makes an empty clip named after its track unless named, cutting what it covers, only when asked", () => {
    expect(SYSTEM_PROMPT).toContain("It also makes a new, empty clip on a track (create) over start_bar to end_bar, both included");
    expect(SYSTEM_PROMPT).toContain('when name is "", after its track');
    expect(SYSTEM_PROMPT).toContain("A clip made over other clips cuts them as a moved clip does");
    expect(SYSTEM_PROMPT).toContain("never make one over another clip unless the user asked for that");
  });

  it("keeps notes inside their clip when it moves them, and writes them into another clip instead", () => {
    expect(SYSTEM_PROMPT).toContain("Notes stay inside their clip");
    expect(SYSTEM_PROMPT).toContain("write them there with write_notes");
    expect(moveOperationWords()).toContain("a note must stay inside its clip and the project");
  });

  it("tells Claude a loop's repeats are changed through the clip's own bars and never written into", () => {
    expect(SYSTEM_PROMPT).toContain("the list marks the bars its repeats play in");
    expect(SYSTEM_PROMPT).toContain("read_region gives a line for each run of repeats in place of their notes");
    expect(SYSTEM_PROMPT).toContain("changing the clip's own bars changes every repeat");
    expect(SYSTEM_PROMPT).toContain("are refused when the bars reach into repeats at all");
    expect(SYSTEM_PROMPT).toContain("copy_bars from repeats copies what is heard there as new notes");
  });

  it("makes a clip over bars with none when a write into them is accepted, and none when it is rejected", () => {
    expect(SYSTEM_PROMPT).toContain(
      "A write into bars where the track has no clip makes a clip over those bars when the user accepts it",
    );
    expect(SYSTEM_PROMPT).toContain("a deleted clip's bars are left with no clip until notes are written there");
    expect(SYSTEM_PROMPT).not.toContain("Notes go only where a track has a clip");
    expect(SYSTEM_PROMPT).not.toContain("so notes cannot be written there");
  });
});

const importCall: ToolCall = { id: "i1", name: "change_clip", input: { operation: "import", track: "", bar: 3, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "" } };
const IMPORTED = "I imported it at bar 3.";

function savedBridgeWithAFilePanel() {
  const bridge = createFakeBridge(project);
  bridge.savedAs = "Song";
  let close = () => {};
  bridge.audioPanelGate = new Promise<void>((resolve) => (close = resolve));
  return { bridge, closeThePanel: () => act(async () => close()) };
}

describe("audio Claude imports", () => {
  it("waits while the user picks a file in SAW's panel, then imports it and says only its name", async () => {
    const { bridge, closeThePanel } = savedBridgeWithAFilePanel();
    const { provider, user } = await renderApp([asks(importCall), says(IMPORTED)], bridge);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("import my vocal take at bar 3{Enter}");
    await waitFor(() => expect(bridge.pickAudioCalls).toBe(1));
    expect(bridge.clipChanges).toEqual([]);
    expect(provider.requests).toHaveLength(1);

    await closeThePanel();
    await screen.findByText(IMPORTED);

    expect(bridge.clipChanges).toEqual([{ type: "import", track: null, bar: 3, pick: 1 }]);
    expect(within(await card()).getByText('Imported "Vox" onto a new audio track "Audio", bar 3')).toBeTruthy();
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).not.toMatch(/\.wav|audio\//);
  });

  it("tells Claude it was cancelled, and changes nothing, when the user closes the panel", async () => {
    const { bridge, closeThePanel } = savedBridgeWithAFilePanel();
    bridge.pickedInAudioPanel = null;
    const { provider, user } = await renderApp([asks(importCall), says("Nothing was imported.")], bridge);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("import my vocal take{Enter}");
    await closeThePanel();
    await screen.findByText("Nothing was imported.");

    expect(bridge.clipChanges).toEqual([]);
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "i1", content: expect.stringMatching(/^cancelled: nothing was imported and nothing changed/), isError: false }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
    expect(screen.getByText("Asked you to pick audio to import at bar 3")).toBeTruthy();
    expect(screen.queryByText(/^Imported audio/)).toBeNull();
  });

  it("is cancelled, opening no panel, while the user's own save or open is under way", async () => {
    const bridge = createFakeBridge(project);
    bridge.savedAs = "Song";
    let finishSaving = () => {};
    bridge.saveGate = new Promise<void>((resolve) => (finishSaving = resolve));
    const { provider, user } = await renderApp([asks(importCall), says("Nothing was imported.")], bridge);
    await act(async () => bridge.chooseFromFileMenu("save"));

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("import my vocal take{Enter}");
    await screen.findByText("Nothing was imported.");
    await act(async () => finishSaving());

    expect(bridge.pickAudioCalls).toBe(0);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("cancelled: nothing was imported");
  });

  it("asks to save a never-saved project first, and a cancel there is a cancelled import too", async () => {
    const bridge = createFakeBridge(project);
    const { provider, user } = await renderApp([asks(importCall), says("Nothing was imported.")], bridge);

    await user.click(await screen.findByLabelText("Ask Claude"));
    await user.keyboard("import my vocal take{Enter}");
    await user.click(within(await screen.findByRole("alertdialog", { name: "Save the project first?" })).getByRole("button", { name: "Cancel" }));
    await screen.findByText("Nothing was imported.");

    expect(bridge.pickAudioCalls).toBe(0);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("cancelled: nothing was imported");
  });
});

describe("what Claude is told about importing audio", () => {
  it("imports only when asked, the user picking the file, and cannot hear it", () => {
    expect(SYSTEM_PROMPT).toContain("import only when the user asks you to");
    expect(SYSTEM_PROMPT).toContain("The user picks the file in SAW's own file panel");
    expect(SYSTEM_PROMPT).toContain("you never see the file or where it was, and you cannot hear audio");
    expect(SYSTEM_PROMPT).toContain("the result says the import was cancelled and nothing changed");
  });
});

describe("what Claude is told about clips landing on audio clips", () => {
  it("says a clip landing inside an audio clip splits it and one over its start trims it, each part playing its file where it did", () => {
    expect(SYSTEM_PROMPT).toContain(
      "A clip landing inside an audio clip splits it around itself, and one over its start trims it to start where that clip ends, as with any clip: each part plays its file where it did, so nothing else heard moves.",
    );
    expect(SYSTEM_PROMPT).not.toContain("no clip can land inside an audio clip");
  });
});

const FADED_IN = 'The audio clip "Chorus take" on "Vocals" (bars 9 to 12) now fades in over 1.5 seconds';
const FADE_OFF = 'The audio clip "Chorus take" on "Vocals" (bars 9 to 12) no longer fades out';
const fadeCall = (id: string, operation: string, seconds: number): ToolCall => ({
  id,
  name: "change_clip",
  input: { operation, track: "Vocals", bar: 9, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "", seconds },
});

describe("an audio clip Claude fades", () => {
  it("fades in at once, with the card saying so, and is undone by the card's Undo button", async () => {
    const bridge = bridgeSaying([FADED_IN], 1);
    const { provider, user } = await renderApp([asks(fadeCall("f1", "fade_in", 1.5)), says("It fades in now.")], bridge);

    await askClaude(user, "fade the chorus take in", "It fades in now.");

    expect(bridge.clipChanges).toEqual([{ type: "fade", track: "Vocals", bar: 9, end: "in", seconds: 1.5 }]);
    await expectEachLineShownAndToldToClaude([FADED_IN], provider, "f1");
    await user.click(within(await card()).getByRole("button", { name: "Undo" }));
    expect(bridge.stepUndoCalls).toEqual([1]);
  });

  it("takes a fade off with 0 seconds", async () => {
    const bridge = bridgeSaying([FADE_OFF], 1);
    const { provider, user } = await renderApp([asks(fadeCall("f2", "fade_out", 0)), says("No fade out now.")], bridge);

    await askClaude(user, "take the fade out off the chorus", "No fade out now.");

    expect(bridge.clipChanges).toEqual([{ type: "fade", track: "Vocals", bar: 9, end: "out", seconds: 0 }]);
    await expectEachLineShownAndToldToClaude([FADE_OFF], provider, "f2");
  });

  it("is refused in the core's words on a clip of notes, with no card", async () => {
    const bridge = createFakeBridge(project);
    const notesHaveNone = 'nothing was changed: the clip "Synth" on "Synth" holds notes, and only an audio clip fades in and out';
    bridge.refuseClipChange = notesHaveNone;
    const call: ToolCall = { id: "f3", name: "change_clip", input: { operation: "fade_in", track: "Synth", bar: 1, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "", seconds: 1 } };
    const { provider, user } = await renderApp([asks(call), says("That clip holds notes.")], bridge);

    await askClaude(user, "fade the synth in", "That clip holds notes.");

    expect(provider.requests[1].messages.at(-1)).toEqual({ role: "toolResults", results: [{ callId: "f3", content: notesHaveNone, isError: true }] });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });

  it("is told in the tool how to fade and that a fade keeps its proposal open", () => {
    const description = changeClipTool(createFakeBridge(project), () => {}).spec.description;

    expect(description).toContain("fade_in, fade_out: fade an audio clip in or out over seconds (0 takes it off), only when asked; the two cannot overlap");
    expect(description).toContain("a rename or a fade keeps it open");
  });
});

const CROSSFADED = 'The audio clip "Verse take" on "Vocals" (bars 1 to 4) now crossfades into "Chorus take" over 0.5 seconds';
const CROSSFADE_OFF = 'The audio clip "Verse take" on "Vocals" (bars 1 to 4) no longer crossfades into "Chorus take"';
const crossfadeCall = (id: string, seconds: number): ToolCall => ({
  id,
  name: "change_clip",
  input: { operation: "crossfade", track: "Vocals", bar: 2, name: "", to_bar: 0, start_bar: 0, end_bar: 0, to_track: "", seconds },
});

describe("two audio clips Claude crossfades", () => {
  it("crossfades at once, with the card saying so, and is undone by the card's Undo button", async () => {
    const bridge = bridgeSaying([CROSSFADED], 1);
    const { provider, user } = await renderApp([asks(crossfadeCall("x1", 0.5)), says("They crossfade now.")], bridge);

    await askClaude(user, "crossfade the verse into the chorus", "They crossfade now.");

    expect(bridge.clipChanges).toEqual([{ type: "crossfade", track: "Vocals", bar: 2, seconds: 0.5 }]);
    await expectEachLineShownAndToldToClaude([CROSSFADED], provider, "x1");
    await user.click(within(await card()).getByRole("button", { name: "Undo" }));
    expect(bridge.stepUndoCalls).toEqual([1]);
  });

  it("takes a crossfade off with 0 seconds", async () => {
    const bridge = bridgeSaying([CROSSFADE_OFF], 1);
    const { provider, user } = await renderApp([asks(crossfadeCall("x2", 0)), says("No crossfade now.")], bridge);

    await askClaude(user, "take the crossfade off", "No crossfade now.");

    expect(bridge.clipChanges).toEqual([{ type: "crossfade", track: "Vocals", bar: 2, seconds: 0 }]);
    await expectEachLineShownAndToldToClaude([CROSSFADE_OFF], provider, "x2");
  });

  it("is refused in the core's words where nothing starts at the clip's end, with no card", async () => {
    const bridge = createFakeBridge(project);
    const apart = 'nothing was changed: no audio clip starts where "Verse take" on "Vocals" ends, so there is nothing to crossfade it with';
    bridge.refuseClipChange = apart;
    const { provider, user } = await renderApp([asks(crossfadeCall("x3", 1)), says("They do not touch.")], bridge);

    await askClaude(user, "crossfade the verse", "They do not touch.");

    expect(provider.requests[1].messages.at(-1)).toEqual({ role: "toolResults", results: [{ callId: "x3", content: apart, isError: true }] });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });

  it("is told in the tool how to crossfade", () => {
    const description = changeClipTool(createFakeBridge(project), () => {}).spec.description;

    expect(description).toContain("crossfade: into the clip starting where it ends.");
  });
});
