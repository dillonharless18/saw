// Seam: Claude changing the project's tracks (adding one, renaming, deleting,
// changing what one plays), from prompt to tool call to the card in the chat
// and its Undo, through the UI.
//
// The bridge is faked at the IPC boundary (it plays the Rust core) and the
// model provider is scripted. The tool loop, the change_track tool, the chat
// panel and the track list run for real.

import { act, cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { createFakeBridge, SOUNDS, track } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, GUTTER, project, useFixedRollSize } from "../testing/rollFixture";
import { asks, createScriptedProvider, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

/** A change_track call with every field, as strict tool use sends it. */
const trackCall = (id: string, input: object): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add", track: null, name: null, sound: "none", ...input },
});
/** Claude adds a bass track, then says so. */
const addsABass: Script[] = [asks(trackCall("t1", { operation: "add", sound: "bass" })), says("I added a bass track.")];
/** The step the fake core gives its first change. */
const FIRST_STEP = 1;

async function renderApp(scripts: Script[] = addsABass, bridge = createFakeBridge(project) /* one track, "Synth" */) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

async function ask(user: ReturnType<typeof userEvent.setup>, question: string, reply: string) {
  await user.click(await screen.findByLabelText("Ask Claude"));
  await user.keyboard(`${question}{Enter}`);
  await screen.findByText(reply);
}

const card = () => screen.findByRole("group", { name: "Project changed" });
const trackNames = () =>
  [...screen.getByRole("navigation", { name: "Tracks" }).querySelectorAll("button.track")].map((button) => button.textContent);

describe("a track Claude adds", () => {
  it("is there at once, in the track list, with a card under the reply saying so", async () => {
    const { bridge, provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    expect(bridge.trackChanges).toEqual([{ type: "add", name: null, sound: "bass" }]);
    expect(trackNames()).toEqual(["Synth", "Bass"]);
    const shown = await card();
    expect(within(shown).getByText('Added the track "Bass" (Bass)')).toBeTruthy();
    expect(shown.closest("[data-entry]")?.textContent).toContain("I added a bass track.");
    // Nothing waited to be accepted, and Claude is told what happened.
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: 'Done: Added the track "Bass" (Bass).', isError: false }],
    });
  });

  it("is offered to Claude with the sounds the core has", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const offered = provider.requests[0].tools.find((tool) => tool.name === "change_track")?.inputSchema as {
      properties: { sound: { enum: unknown[] } };
    };
    expect(offered.properties.sound.enum).toEqual([...SOUNDS.map((sound) => sound.id), "none"]);
  });

  it("is undone, exactly, by the card's Undo button", async () => {
    const { bridge, user } = await renderApp();
    await ask(user, "I need a bass", "I added a bass track.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    const shown = await card();
    expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull();
    expect(within(shown).getByText(/Undone/)).toBeTruthy();
  });
});

describe("the other changes Claude makes to the tracks", () => {
  it("each take effect at once and each have a card under the reply", async () => {
    const setsUp: Script[] = [
      asks(trackCall("t1", { operation: "add", sound: "drums", name: "Kit" })),
      asks(trackCall("t2", { operation: "rename", track: "Synth", name: "Keys" })),
      asks(trackCall("t3", { operation: "set_sound", track: "Keys", sound: "epiano" })),
      says("Set up."),
    ];
    const { bridge, user } = await renderApp(setsUp);

    await ask(user, "drums, and make the synth an electric piano called Keys", "Set up.");

    expect(bridge.trackChanges).toEqual([
      { type: "add", name: "Kit", sound: "drums" },
      { type: "rename", track: "Synth", name: "Keys" },
      { type: "setSound", track: "Keys", sound: "epiano" },
    ]);
    expect(trackNames()).toEqual(["Keys", "Kit"]);
    expect((screen.getByRole("combobox", { name: "Keys: sound" }) as HTMLSelectElement).value).toBe("epiano");
    const cards = await screen.findAllByRole("group", { name: "Project changed" });
    expect(cards).toHaveLength(3);
    expect(within(cards[0]).getByText('Added the track "Kit" (Drums)')).toBeTruthy();
    expect(within(cards[1]).getByText('Renamed the track "Synth" to "Keys"')).toBeTruthy();
    expect(within(cards[2]).getByText('The track "Keys" plays Electric piano')).toBeTruthy();
    // Each is its own undo step, taken back last first: the latest card is the one that offers Undo.
    expect(cards.map((each) => within(each).queryByRole("button", { name: "Undo" }) !== null)).toEqual([false, false, true]);
  });

  it("gives a track a copy straight after it when Claude duplicates it, with a card", async () => {
    const { bridge, user } = await renderApp([asks(trackCall("t1", { operation: "duplicate", track: "Synth" })), says("Doubled.")]);

    await ask(user, "double the synth", "Doubled.");

    expect(bridge.trackChanges).toEqual([{ type: "duplicate", track: "Synth", name: null }]);
    expect(trackNames()).toEqual(["Synth", "Synth copy"]);
    // The fixture's synth has two notes; the card says so, in the core's words, and offers its Undo.
    const shown = await card();
    expect(within(shown).getByText('Duplicated the track "Synth" as "Synth copy" (with its 2 notes)')).toBeTruthy();
    expect(within(shown).getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("takes a track away when Claude deletes it", async () => {
    const twoTracks = createFakeBridge(project);
    twoTracks.respondTrackChange({ type: "add", name: "Spare", sound: "synth" });
    const { bridge, user } = await renderApp(
      [asks(trackCall("t1", { operation: "delete", track: "Spare" })), says("Deleted it.")],
      twoTracks,
    );

    await ask(user, "delete the Spare track", "Deleted it.");

    expect(bridge.trackChanges).toEqual([{ type: "delete", track: "Spare" }]);
    expect(trackNames()).toEqual(["Synth"]);
    expect(within(await card()).getByText('Deleted the track "Spare", which had no notes')).toBeTruthy();
  });
});

describe("a part asked for that there is no track for", () => {
  it("gets its track, and then its notes as a proposal on that track, in one reply", async () => {
    const addsThenWrites: Script[] = [
      asks(trackCall("t1", { operation: "add", sound: "bass" })),
      asks({
        id: "w1",
        name: "write_notes",
        input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "1.1.000 C2 1/4 v100", variation: null, extend: false },
      }),
      says("I added a bass track and proposed a line on it."),
    ];
    const { bridge, user } = await renderApp(addsThenWrites);

    await ask(user, "give me a bassline", "I added a bass track and proposed a line on it.");

    expect(bridge.trackChanges).toEqual([{ type: "add", name: null, sound: "bass" }]);
    expect(bridge.writeCalls.map((write) => write.track)).toEqual(["Bass"]);
    // The track is there for good (with its card and Undo); the notes wait to be accepted.
    expect(within(await card()).getByText('Added the track "Bass" (Bass)')).toBeTruthy();
    expect(await screen.findByRole("group", { name: "Proposed change" })).toBeTruthy();
  });
});

describe("a change to the tracks that the core refuses", () => {
  it("goes back to Claude in the core's words, and no card is shown", async () => {
    const bridge = createFakeBridge(project);
    bridge.refuseTrackChange = 'nothing was changed: "Synth" is the only track, and a project keeps at least one.';
    const { provider, user } = await renderApp(
      [asks(trackCall("t1", { operation: "delete", track: "Synth" })), says("I can't: it is the only track.")],
      bridge,
    );

    await ask(user, "delete the synth track", "I can't: it is the only track.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: bridge.refuseTrackChange, isError: true }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
    expect(trackNames()).toEqual(["Synth"]);
  });
});

describe("what Claude is told about changing tracks", () => {
  it("is to add a track when none fits, and to delete one only when asked to in so many words", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("add one with the change_track tool and then propose the notes on it");
    expect(told).toContain("Delete a track only when the user has asked, in so many words, for that track to be deleted");
  });

  it("is not to write chords on a track whose sound plays one note at a time, and why", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("plays one note at a time");
    expect(told).toContain("only the lowest note of a chord is heard");
    expect(told).toContain("a note that starts before the one before it ends cuts that one short");
    expect(told).toContain("do not write chords on it");
  });
});

describe("a track Claude mutes", () => {
  it("is muted at once, as the track list shows, with no card: it is not a step to undo", async () => {
    const mutes: Script[] = [
      asks({ id: "m1", name: "mix_track", input: { track: "Synth", muted: true, soloed: null, volume: null } }),
      says("I muted the synth."),
    ];
    const { bridge, user } = await renderApp(mutes);
    const mute = () => screen.getByRole("button", { name: "Synth: mute" });
    expect(mute().getAttribute("aria-pressed")).toBe("false");

    await ask(user, "mute the synth", "I muted the synth.");

    expect(bridge.mixCalls).toEqual([{ track: "Synth", muted: true, soloed: null, volumePercent: null }]);
    expect(mute().getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });
});

describe("a track whose volume Claude sets", () => {
  it("has its fader moved there, even after the user has moved it by hand", async () => {
    const QUIETER = 40;
    const turnsDown: Script[] = [
      asks({ id: "m1", name: "mix_track", input: { track: "Synth", muted: null, soloed: null, volume: QUIETER } }),
      says("I turned the synth down."),
    ];
    const { user } = await renderApp(turnsDown);
    const fader = () => screen.getByRole("slider", { name: "Synth: volume" });
    // The user takes it to the bottom first, so the fader has held a position of its own.
    fader().focus();
    await user.keyboard("{Home}");
    await act(async () => {});
    expect(fader().getAttribute("aria-valuenow")).toBe("0");

    await ask(user, "turn the synth down a bit", "I turned the synth down.");

    expect(fader().getAttribute("aria-valuenow")).toBe(String(QUIETER));
  });
});

describe("what Claude is told about the mix", () => {
  it("is that it is not undone with Command-Z, and not to be touched unasked", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("Command-Z will not take it back");
    expect(told).toContain("Do not mute, solo or turn down a track the user did not ask about");
  });
});

describe("the view Claude changes", () => {
  /** A set_view call with every field, as strict tool use sends it. */
  const viewCall = (id: string, input: object): ToolCall => ({
    id,
    name: "set_view",
    input: {
      track: null,
      grid: "unchanged",
      show_start_bar: null,
      show_end_bar: null,
      select: "unchanged",
      select_start_bar: null,
      select_end_bar: null,
      ...input,
    },
  });
  const showing = () => screen.getByRole("navigation", { name: "Tracks" }).querySelector("button.track.is-shown")?.textContent;
  /** The id the bass has in a project with one beside the synth. */
  const BASS = 2;
  /** A bridge whose project has a bass track beside the synth. */
  const withBass = () => createFakeBridge({ ...project, tracks: [...project.tracks, track(BASS, "Bass", { sound: "bass" })] });

  it("is the track showing, the Grid and the selection, as the user sees them at once", async () => {
    const looks: Script[] = [
      asks(viewCall("v1", { grid: "1/8", select: "bars", select_start_bar: 1, select_end_bar: 2 })),
      says("There."),
    ];
    const { provider, user } = await renderApp(looks);
    expect((screen.getByLabelText("Grid") as HTMLSelectElement).selectedOptions[0].textContent).toBe("1/16");

    await ask(user, "eighths, and select everything", "There.");

    expect((screen.getByLabelText("Grid") as HTMLSelectElement).selectedOptions[0].textContent).toBe("1/8");
    // The fixture's synth has two notes, one in each bar.
    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toMatchObject({
      role: "toolResults",
      results: [{ callId: "v1", isError: false }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });

  it("shows another track when asked to, and tells Claude when there is no such track", async () => {
    const shows: Script[] = [
      asks(viewCall("v1", { track: "Keys" })),
      asks(viewCall("v2", { track: "Bass" })),
      says("Here is the bass."),
    ];
    const { provider, user } = await renderApp(shows, withBass());
    expect(showing()).toBe("Synth");

    await ask(user, "show me the keys", "Here is the bass.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [
        { callId: "v1", content: 'nothing was changed: there is no track named "Keys". The tracks are: "Synth", "Bass".', isError: true },
      ],
    });
    expect(showing()).toBe("Bass");
  });

  it("brings the bars asked for into view: a click at the left of the editor then lands in them", async () => {
    const zooms: Script[] = [asks(viewCall("v1", { show_start_bar: 2, show_end_bar: 2 })), says("Bar 2.")];
    const { bridge, user } = await renderApp(zooms);
    const BAR_TICKS = 3_840;

    await ask(user, "zoom in on bar 2", "Bar 2.");
    await act(async () => {});
    // Just inside the editor's left edge, on an empty row: with all of the two bars in view this is the start of bar 1.
    await click(screen.getByLabelText("Piano roll"), { clientX: GUTTER + 2, clientY: 10 });

    const added = bridge.commands.at(-1);
    expect(added).toMatchObject({ type: "addNote" });
    expect((added as { startTick: number }).startTick).toBe(BAR_TICKS);
  });

  it("selects on the track it is asked to show, in one call", async () => {
    const bassNote = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: 0, durationTicks: 960, velocity: 100 };
    const bridge = createFakeBridge({
      ...project,
      tracks: [...project.tracks, track(BASS, "Bass", { sound: "bass" })],
      notes: [...project.notes, bassNote],
    });
    const { user } = await renderApp(
      [asks(viewCall("v1", { track: "Bass", select: "bars", select_start_bar: 1, select_end_bar: 1 })), says("The bass, bar 1.")],
      bridge,
    );

    await ask(user, "select the first bar of the bass", "The bass, bar 1.");

    expect(showing()).toBe("Bass");
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("tells Claude when the core refuses a switch, and does not say it was done", async () => {
    const bridge = withBass();
    bridge.setOthersShown = async () => {
      throw "the project is read-only";
    };
    const { provider, user } = await renderApp(
      [asks({ id: "b1", name: "set_notes_behind", input: { all: false, track: null, on_others: null, others_here: null } }), says("I could not.")],
      bridge,
    );

    await ask(user, "hide the other tracks", "I could not.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "b1", content: "nothing more was changed: the project is read-only", isError: true }],
    });
  });

  it("is not told to move the user's view or selection unasked, nor that it can play or undo", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("Do not change the track showing or the selection unasked");
    expect(told).toContain("You cannot press play or stop, move the playhead, or undo and redo");
  });

  it("is told to Claude with each question: the Grid step, beside the track showing and the selection", async () => {
    const { provider, user } = await renderApp();

    await ask(user, "I need a bass", "I added a bass track.");

    const sent = provider.requests[0].messages[0];
    expect(sent).toMatchObject({ role: "user" });
    expect((sent as { text: string }).text).toContain("The user's Grid step is 1/16. Their editor has bars 1 to 2 in view.");
  });

  it("includes the switches for other tracks' notes, which the core is asked to set", async () => {
    const hides: Script[] = [
      asks({ id: "b1", name: "set_notes_behind", input: { all: false, track: "Bass", on_others: null, others_here: false } }),
      says("Hidden."),
    ];
    const bridge = withBass();
    const { user } = await renderApp(hides, bridge);

    await ask(user, "hide the other tracks", "Hidden.");

    expect(bridge.othersShownCalls).toEqual([false]);
    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "showsOthers", on: false } }]);
  });
});
