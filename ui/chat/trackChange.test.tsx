import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ToolCall } from "../model/provider";
import { askClaude } from "../testing/askClaude";
import { clipOverBars, createFakeBridge, PADS, track } from "../testing/fakeBridge";
import { SOUNDS } from "../testing/fakeSounds";
import { renderLoaded, renderLoadedInMix } from "../testing/renderLoaded";
import { addNoteByHand, click, GUTTER, high, low, onLow, pressKey, project, ref, useFixedRollSize } from "../testing/rollFixture";
import { SAWS_REVERB } from "../drawnEffects";
import { SYSTEM_PROMPT } from "./systemPrompt";
import { asks, createScriptedProvider, offeredTool, says, type Script } from "../testing/scriptedProvider";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const trackCall = (id: string, input: object): ToolCall => ({
  id,
  name: "change_track",
  input: { operation: "add", track: null, name: null, sound: "none", ...input },
});
const addsABass: Script[] = [asks(trackCall("t1", { operation: "add", sound: "bass", name: "Bass" })), says("I added a bass track.")];
const FIRST_STEP = 1;

async function renderApp(scripts: Script[] = addsABass, bridge = createFakeBridge(project)) {
  const provider = createScriptedProvider(...scripts);
  await renderLoaded(<App bridge={bridge} createProvider={() => provider} />);
  return { bridge, provider, user: userEvent.setup() };
}

const card = () => screen.findByRole("group", { name: "Project changed" });
const trackNames = () =>
  [...screen.getByRole("navigation", { name: "Tracks" }).querySelectorAll("button.track")].map((button) => button.textContent);

describe("a track Claude adds", () => {
  it("is there at once, in the track list, with a card under the reply saying so", async () => {
    const { bridge, provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(bridge.trackChanges).toEqual([{ type: "add", name: "Bass", sound: "bass" }]);
    expect(trackNames()).toEqual(["Synth", "Bass"]);
    const shown = await card();
    expect(within(shown).getByText('Added the track "Bass" (Bass)')).toBeTruthy();
    expect(shown.closest("[data-entry]")?.textContent).toContain("I added a bass track.");
    expect(screen.queryByRole("group", { name: "Proposed change" })).toBeNull();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "t1", content: 'Done: Added the track "Bass" (Bass).', isError: false }],
    });
  });

  it("is offered to Claude with the sounds the core has, and then an audio track", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const offered = offeredTool(provider.requests[0], "change_track").inputSchema as {
      properties: { sound: { enum: unknown[] } };
    };
    expect(offered.properties.sound.enum).toEqual([...SOUNDS.map((sound) => sound.id), "audio", "none"]);
  });

  it("is undone, exactly, by the card's Undo button", async () => {
    const { bridge, user } = await renderApp();
    await askClaude(user, "I need a bass", "I added a bass track.");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    const shown = await card();
    await waitFor(() => expect(within(shown).queryByRole("button", { name: "Undo" })).toBeNull());
    expect(within(shown).getByText(/Undone/)).toBeTruthy();
  });
});

describe("the other changes Claude makes to the tracks", () => {
  it("each take effect at once and share one card under the reply", async () => {
    const setsUp: Script[] = [
      asks(trackCall("t1", { operation: "add", sound: "drums", name: "Kit" })),
      asks(trackCall("t2", { operation: "rename", track: "Synth", name: "Keys" })),
      asks(trackCall("t3", { operation: "set_sound", track: "Keys", sound: "epiano" })),
      says("Set up."),
    ];
    const { bridge, user } = await renderApp(setsUp);

    await askClaude(user, "drums, and make the synth an electric piano called Keys", "Set up.");

    expect(bridge.trackChanges).toEqual([
      { type: "add", name: "Kit", sound: "drums" },
      { type: "rename", track: "Synth", name: "Keys" },
      { type: "setSound", track: "Keys", sound: "epiano" },
    ]);
    expect(trackNames()).toEqual(["Keys", "Kit"]);
    expect(screen.getByRole("button", { name: "Keys: edit sound Electric piano" })).toBeTruthy();
    const [shown, ...more] = await screen.findAllByRole("group", { name: "Project changed" });
    expect(more).toEqual([]);
    expect(within(shown).getAllByRole("list").map((change) => change.textContent)).toEqual([
      'Added the track "Kit" (Drums)',
      'Renamed the track "Synth" to "Keys"',
      'The track "Keys" plays Electric piano',
    ]);
    expect(within(shown).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });

  it("gives a track a copy straight after it when Claude duplicates it, with a card", async () => {
    const { bridge, user } = await renderApp([asks(trackCall("t1", { operation: "duplicate", track: "Synth" })), says("Doubled.")]);

    await askClaude(user, "double the synth", "Doubled.");

    expect(bridge.trackChanges).toEqual([{ type: "duplicate", track: "Synth", name: null }]);
    expect(trackNames()).toEqual(["Synth", "Synth copy"]);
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

    await askClaude(user, "delete the Spare track", "Deleted it.");

    expect(bridge.trackChanges).toEqual([{ type: "delete", track: "Spare" }]);
    expect(trackNames()).toEqual(["Synth"]);
    expect(within(await card()).getByText('Deleted the track "Spare", which had no notes')).toBeTruthy();
  });
});

describe("a plugin Claude puts on tracks", () => {
  const SAMPLER = "au:aumu:Smpl:ACME";

  it("plays on each track asked for at once, with a line on the reply's card for each, and comes off with clear_plugin", async () => {
    const twoTracks = createFakeBridge(project);
    twoTracks.respondTrackChange({ type: "add", name: "Pad", sound: "synth" });
    const { bridge, user } = await renderApp(
      [
        asks(trackCall("t1", { operation: "set_plugin", track: "Synth", plugin: SAMPLER })),
        asks(trackCall("t2", { operation: "set_plugin", track: "Pad", plugin: SAMPLER })),
        asks(trackCall("t3", { operation: "clear_plugin", track: "Pad" })),
        says("Both play the sampler; the pad is back on its synth."),
      ],
      twoTracks,
    );

    await askClaude(user, "put the sampler on both, then take it off the pad", "Both play the sampler; the pad is back on its synth.");

    expect(bridge.trackChanges).toEqual([
      { type: "setPlugin", track: "Synth", plugin: SAMPLER },
      { type: "setPlugin", track: "Pad", plugin: SAMPLER },
      { type: "clearPlugin", track: "Pad" },
    ]);
    expect(screen.getByRole("button", { name: `Synth: open plugin ${SAMPLER}` })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Pad: edit sound Synth" })).toBeTruthy();
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      `The track "Synth" plays the plugin "${SAMPLER}"`,
      `The track "Pad" plays the plugin "${SAMPLER}"`,
      'The track "Pad" plays its built-in sound, Synth',
    ]);
    expect(within(await card()).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });
});

describe("a track Claude moves", () => {
  const threeTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass"), track(3, "Drums")] };

  it("takes the place Claude gives, counted from 1 at the top, with a card and one Undo", async () => {
    const { bridge, user } = await renderApp(
      [asks(trackCall("m1", { operation: "move", track: "Drums", amount: 1 })), says("The drums are at the top now.")],
      createFakeBridge(threeTracks),
    );

    await askClaude(user, "put the drums first", "The drums are at the top now.");

    expect(bridge.trackChanges).toEqual([{ type: "move", track: "Drums", place: 0 }]);
    expect(trackNames()).toEqual(["Drums", "Synth", "Bass"]);
    expect(within(await card()).getByText('Moved the track "Drums" to place 1 (it was in place 3)')).toBeTruthy();
    expect(within(await card()).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });

  it("is offered move among change_track's operations, and told to reorder only when asked", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const offered = offeredTool(provider.requests[0], "change_track").inputSchema as { properties: { operation: { enum: string[] } } };
    expect(offered.properties.operation.enum).toContain("move");
    expect(SYSTEM_PROMPT).toContain("move puts a track in place amount among the tracks, 1 at the top");
  });

  it("is told that the track list names the sound a plugin is on, where SAW can read it", () => {
    expect(SYSTEM_PROMPT).toContain("and the sound it is on (\"on its sound ...\") where SAW can read that from the plugin's saved settings");
  });
});

describe("effects Claude adds to a track and removes", () => {
  const ECHO = "au:aufx:Echo:ACME";
  const DELAY = "au:aufx:Dlay:ACME";

  it("go on at the end of the track's effects and come off by their place, with a line on the reply's card for each", async () => {
    const { bridge, user } = await renderApp([
      asks(trackCall("e1", { operation: "add_effect", track: "Synth", plugin: ECHO })),
      asks(trackCall("e2", { operation: "add_effect", track: "Synth", plugin: DELAY })),
      asks(trackCall("e3", { operation: "remove_effect", track: "Synth", amount: 1 })),
      says("The synth goes through the delay now."),
    ]);

    await askClaude(user, "put the echo and the delay on the synth, then take the echo off", "The synth goes through the delay now.");

    expect(bridge.trackChanges).toEqual([
      { type: "addEffect", track: "Synth", plugin: ECHO },
      { type: "addEffect", track: "Synth", plugin: DELAY },
      { type: "removeEffect", track: "Synth", place: 0 },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      `Added the effect "${ECHO}" to the track "Synth", in place 1`,
      `Added the effect "${DELAY}" to the track "Synth", in place 2`,
      `Removed the effect "${ECHO}" from place 1 on the track "Synth"`,
    ]);
    expect(within(await card()).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });

  it("moves onto another track, last among its effects, with a line on the reply's card", async () => {
    const withBass = createFakeBridge({ ...project, tracks: [track(1, "Synth", { effects: [ECHO] }), track(2, "Bass", { sound: "bass", effects: [DELAY] })] });
    const { bridge, user } = await renderApp([asks(trackCall("m1", { operation: "move_effect", track: "Synth", amount: 1, name: "Bass" })), says("The echo is on the bass now.")], withBass);

    await askClaude(user, "move the echo from the synth to the bass", "The echo is on the bass now.");

    expect(bridge.trackChanges).toEqual([{ type: "moveEffect", track: "Synth", place: 0, to: "Bass" }]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      `Moved the effect "${ECHO}" from place 1 on the track "Synth" to place 2 on the track "Bass"`,
    ]);
  });
});

describe("effects Claude switches off and on", () => {
  const ECHO = "au:aufx:Echo:ACME";

  it("switch by their place, each with a line on the reply's card, and the track's switch follows", async () => {
    const echoed = createFakeBridge({ ...project, tracks: [track(1, "Synth", { effects: [ECHO, ECHO] })] });
    const { bridge, user } = await renderApp(
      [
        asks(trackCall("o1", { operation: "effect_off", track: "Synth", amount: 2 })),
        asks(trackCall("o2", { operation: "effect_on", track: "Synth", amount: 2 })),
        asks(trackCall("o3", { operation: "effect_off", track: "Synth", amount: 1 })),
        says("The first echo is off."),
      ],
      echoed,
    );

    await askClaude(user, "try the synth without the second echo, then put it back and drop the first", "The first echo is off.");

    expect(bridge.trackChanges).toEqual([
      { type: "switchEffect", track: "Synth", place: 1, on: false },
      { type: "switchEffect", track: "Synth", place: 1, on: true },
      { type: "switchEffect", track: "Synth", place: 0, on: false },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      `Switched off the effect "${ECHO}" in place 2 on the track "Synth"`,
      `Switched on the effect "${ECHO}" in place 2 on the track "Synth"`,
      `Switched off the effect "${ECHO}" in place 1 on the track "Synth"`,
    ]);
    expect(screen.getByRole("button", { name: `Synth: switch effect 1, ${ECHO}` }).getAttribute("aria-pressed")).toBe("false");
  });
});

describe("sound settings Claude changes", () => {
  it("are one step with a line on the reply's card and one Undo", async () => {
    const { bridge, user } = await renderApp([
      asks(trackCall("s1", { operation: "set_sound_settings", track: "Synth", sound_settings: "breath 0.3, vibrato 0.01" })),
      says("The synth is breathier now."),
    ]);

    await askClaude(user, "make the synth breathier", "The synth is breathier now.");

    expect(bridge.trackChanges).toEqual([{ type: "setSoundSettings", track: "Synth", settings: "breath 0.3, vibrato 0.01" }]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual(['Sound settings of "Synth": breath 0.3, vibrato 0.01']);
    expect(within(await card()).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });

  it("are what Claude is told to change for how a sound sounds, from the values the track list gives, and never for the mix", () => {
    expect(SYSTEM_PROMPT).toContain("\"sound settings changed from Flute's: breath 0.3 (Flute's 0.05)\"");
    expect(SYSTEM_PROMPT).toContain("change_track's set_sound_settings changes them");
    expect(SYSTEM_PROMPT).toContain("a quieter track is its volume, not its loudness setting");
  });
});

describe("a plugin's controls Claude sets", () => {
  const DELAY = "au:aufx:Dlay:ACME";

  it("are one step with a line on the reply's card and one Undo", async () => {
    const { bridge, user } = await renderApp([
      asks(trackCall("p1", { operation: "add_effect", track: "Synth", plugin: DELAY })),
      asks(trackCall("p2", { operation: "set_plugin_controls", track: "Synth", amount: 1, controls: "Delay Time 0.5, Feedback 30" })),
      says("The synth's delay is shorter now."),
    ]);

    await askClaude(user, "put a shorter delay on the synth", "The synth's delay is shorter now.");

    expect(bridge.trackChanges).toEqual([
      { type: "addEffect", track: "Synth", plugin: DELAY },
      { type: "setPluginControls", track: "Synth", place: 1, controls: "Delay Time 0.5, Feedback 30" },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      `Added the effect "${DELAY}" to the track "Synth", in place 1`,
      `Controls of "${DELAY}" on "Synth": Delay Time 0.5, Feedback 30`,
    ]);
    expect(within(await card()).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
  });

  it("are what Claude is told to set by the names plugin_controls lists, after reading them", () => {
    expect(SYSTEM_PROMPT).toContain("change_track's set_plugin_controls sets them");
    expect(SYSTEM_PROMPT).toContain("each control's name exactly as plugin_controls lists it");
    expect(SYSTEM_PROMPT).toContain("Read the controls first");
  });
});

describe("a glide time Claude sets", () => {
  const withABass = createFakeBridge({ ...project, tracks: [...project.tracks, track(2, "Bass", { sound: "bass", clips: [] })] });
  const slides: Script[] = [asks(trackCall("g1", { operation: "set_glide", track: "Bass", amount: 200 })), says("The bass slides for longer now.")];
  const glide = () => screen.getByRole("textbox", { name: "Bass: glide" }) as HTMLInputElement;

  it("is set at once, shown in the bass sound's window, with a card whose Undo puts the old time back", async () => {
    const { bridge, user } = await renderApp(slides, withABass);
    await user.click(within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { name: /^Bass: edit sound/ }));

    await askClaude(user, "make the bass slide more", "The bass slides for longer now.");

    expect(bridge.trackChanges).toEqual([{ type: "setGlide", track: "Bass", ms: 200 }]);
    expect(glide().value).toBe("200");
    const shown = await card();
    expect(within(shown).getByText('The track "Bass" glides for 200 ms (it glided for 50 ms)')).toBeTruthy();

    await user.click(within(shown).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    await waitFor(() => expect(glide().value).toBe("50"));
  });
});

describe("a track Claude deletes", () => {
  const threeTracks = { ...project, tracks: [track(1, "Synth"), track(2, "Bass"), track(3, "Lead")] };
  const deletes = (name: string): Script[] => [asks(trackCall("t1", { operation: "delete", track: name })), says("Deleted it.")];
  const showing = () => within(screen.getByRole("navigation", { name: "Tracks" })).getByRole("button", { current: true }).textContent;

  async function claudeDeletes(name: string, showingFirst: string) {
    const opened = await renderApp(deletes(name), createFakeBridge(threeTracks));
    await opened.user.click(screen.getByRole("button", { name: showingFirst }));
    await askClaude(opened.user, `delete the ${name} track`, "Deleted it.");
    return opened;
  }

  it("shows the track after it, when it was the one showing", async () => {
    await claudeDeletes("Bass", "Bass");

    expect(trackNames()).toEqual(["Synth", "Lead"]);
    expect(showing()).toBe("Lead");
  });

  it("shows the track before it, when it was last and showing", async () => {
    await claudeDeletes("Lead", "Lead");

    expect(trackNames()).toEqual(["Synth", "Bass"]);
    expect(showing()).toBe("Bass");
  });

  it("leaves the track showing where it is, when it was not the one showing", async () => {
    await claudeDeletes("Synth", "Lead");

    expect(trackNames()).toEqual(["Bass", "Lead"]);
    expect(showing()).toBe("Lead");
  });

  it("comes back and shows again when the card's Undo is pressed, as after a hand undo", async () => {
    const { bridge, user } = await claudeDeletes("Bass", "Bass");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    await waitFor(() => expect(trackNames()).toEqual(["Synth", "Bass", "Lead"]));
    expect(showing()).toBe("Bass");
  });

  it("lets go of its selected notes, as a hand delete does, so the card's Undo does not bring them back selected", async () => {
    const { user } = await renderApp(deletes("Synth"), createFakeBridge(threeTracks));
    await click(screen.getByLabelText("Piano roll"), onLow);
    expect(screen.getByText("1 note selected")).toBeTruthy();
    await askClaude(user, "delete the Synth track", "Deleted it.");
    expect(showing()).toBe("Bass");

    await user.click(within(await card()).getByRole("button", { name: "Undo" }));

    await waitFor(() => expect(showing()).toBe("Synth"));
    expect(screen.queryByText("1 note selected")).toBeNull();
  });
});

describe("a part asked for that there is no track for", () => {
  it("gets its track, and then its notes as a proposal on that track, in one reply", async () => {
    const addsThenWrites: Script[] = [
      asks(trackCall("t1", { operation: "add", sound: "bass", name: "Bass" })),
      asks({
        id: "w1",
        name: "write_notes",
        input: { track: "Bass", start_bar: 1, end_bar: 1, notes: "1.1.000 C2 1/4 v100", variation: null, extend: false, summary: "A test change." },
      }),
      says("I added a bass track and proposed a line on it."),
    ];
    const { bridge, user } = await renderApp(addsThenWrites);

    await askClaude(user, "give me a bassline", "I added a bass track and proposed a line on it.");

    expect(bridge.trackChanges).toEqual([{ type: "add", name: "Bass", sound: "bass" }]);
    expect(bridge.writeCalls.map((write) => write.track)).toEqual(["Bass"]);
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

    await askClaude(user, "delete the synth track", "I can't: it is the only track.");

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

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("add one with the change_track tool and then propose the notes on it");
    expect(told).toContain("Delete a track only when the user has asked, in so many words, for that track to be deleted");
  });

  it("is not to write chords on a track whose sound plays one note at a time, and why", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("plays one note at a time");
    expect(told).toContain("only the lowest note of a chord is heard");
    expect(told).toContain("a note that starts before the one before it ends cuts that one short");
    expect(told).toContain("do not write chords on it");
  });

  it("is that on such a track an overlapping note glides and a touching one does not, and how to write each", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("a note that starts before the one before it ends cuts that one short and is glided into");
    expect(told).toContain("the pitch slides from the one before to it, and it is not struck again");
    expect(told).toContain("Notes that only touch, one ending where the next starts, do not glide");
    expect(told).toContain("To slide into a note, start it a little before the one before it ends");
    expect(told).toContain("when no slide is wanted, end each note where the next one starts or before");
  });

  it("is that the slide takes the track's glide time, which the track list gives", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("The slide takes the track's glide time, which the track list gives with the track (\"glide 50 ms\")");
    expect(told).toContain("0 ms is no slide, the pitch changing at once");
  });
});

describe("what Claude is told about the glide time", () => {
  it("is when to set it, that it only matters where notes overlap, and where the current value is", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("change_track's set_glide sets a one-note track's glide time");
    expect(told).toContain('"make the bass slide more", "shorter slides", "no slides" (0)');
    expect(told).toContain("It only matters where notes overlap: a slide is written as overlapping notes");
    expect(told).toContain("The current value is in the track list");
    expect(told).toContain("it keeps an open proposal open, as a rename does");
  });
});

describe("a track Claude mutes", () => {
  const mixCall = (id: string, input: object): ToolCall => ({
    id,
    name: "mix_track",
    input: { track: "Synth", muted: null, soloed: null, volume: null, ...input },
  });
  const mutes: Script[] = [asks(mixCall("m1", { muted: true })), says("I muted the synth.")];
  const mute = () => screen.getByRole("button", { name: "Synth: mute" });

  it("is muted at once, as the track list shows, with no card while its mix changes are not undo steps", async () => {
    const { bridge, user } = await renderApp(mutes);
    expect(mute().getAttribute("aria-pressed")).toBe("false");

    await askClaude(user, "mute the synth", "I muted the synth.");

    expect(bridge.mixCalls).toEqual([{ track: "Synth", muted: true, soloed: null, volumePercent: null }]);
    expect(mute().getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });

  it("stays as an app's later unmute left it, when Claude's earlier mute is answered after the app's work shows", async () => {
    const bridge = createFakeBridge(project);
    const mixedByClaude = bridge.mixTrack;
    bridge.mixTrack = async (change) => {
      const made = await mixedByClaude(change);
      const unmuted = made.project.tracks.map((track) => ({ ...track, muted: false }));
      bridge.emitOutsideWork({ app: "Cursor", proposal: null, broughtBackFrom: null, settings: [], mixed: [], project: { ...made.project, tracks: unmuted, edition: 2 } });
      return { ...made, project: { ...made.project, edition: 1 } };
    };
    const { user } = await renderApp(mutes, bridge);

    await askClaude(user, "mute the synth", "I muted the synth.");

    expect(mute().getAttribute("aria-pressed")).toBe("false");
  });

  it("has a card with Undo while its mix changes are undo steps, and the card's Undo unmutes it", async () => {
    const bridge = createFakeBridge(project);
    bridge.mixChangesUndoable = true;
    const { user } = await renderApp(mutes, bridge);

    await askClaude(user, "mute the synth", "I muted the synth.");

    const shown = await card();
    expect(within(shown).getByText('Muted "Synth"')).toBeTruthy();
    expect(mute().getAttribute("aria-pressed")).toBe("true");
    await user.click(within(shown).getByRole("button", { name: "Undo" }));
    expect(bridge.stepUndoCalls).toEqual([FIRST_STEP]);
    await waitFor(() => expect(mute().getAttribute("aria-pressed")).toBe("false"));
    expect(within(await card()).getByText(/Undone/)).toBeTruthy();
  });

  it("lists a solo and a volume change in one card worded as the other settings cards are, with one Undo", async () => {
    const bridge = createFakeBridge(project);
    bridge.mixChangesUndoable = true;
    const solosAndTurnsDown: Script[] = [asks(mixCall("m1", { soloed: true })), asks(mixCall("m2", { volume: 60 })), says("Soloed and turned down.")];
    const { user } = await renderApp(solosAndTurnsDown, bridge);

    await askClaude(user, "solo the synth and turn it down", "Soloed and turned down.");

    const [shown, ...more] = await screen.findAllByRole("group", { name: "Project changed" });
    expect(more).toEqual([]);
    expect(within(shown).getAllByRole("listitem").map((line) => line.textContent)).toEqual(['Soloed "Synth"', 'Volume "Synth" 100% → 60%']);
    expect(within(shown).getAllByRole("button", { name: "Undo" })).toHaveLength(1);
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
    fader().focus();
    await user.keyboard("{Home}");
    await waitFor(() => expect(fader().getAttribute("aria-valuenow")).toBe("0"));

    await askClaude(user, "turn the synth down a bit", "I turned the synth down.");

    expect(fader().getAttribute("aria-valuenow")).toBe(String(QUIETER));
  });
});

describe("what Claude is told about the mix", () => {
  it("is that the user's faders read in dB, how its 0 to 100 reads there, and to say a volume to the user in dB", () => {
    expect(SYSTEM_PROMPT).toContain("The user's faders, track and master, in Write and in Mix, read in dB");
    expect(SYSTEM_PROMPT).toContain("100 is 0.0 dB, 70 is −6.2 dB, 50 is −12.0 dB, 25 is −24.1 dB, 10 is −40.0 dB and 0 is −∞ dB");
    expect(SYSTEM_PROMPT).toContain("When you tell the user where a fader stands, say it in dB, as their faders do, not in percent");
  });

  it("is that whether Command-Z takes it back is the switch in Settings, told in the context, and not to be touched unasked", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("Whether it is an undo step is the user's choice, Undo Claude's Mix Changes in SAW's Settings, and <project_context> says which way it is set.");
    expect(told).toContain("While your mix_track changes are undo steps, Command-Z takes each call back, and you may tell the user they can undo it.");
    expect(told).toContain("While they are not, Command-Z will not take it back: never say the user can undo it");
    expect(told).toContain("Do not mute, solo or turn down a track the user did not ask about");
  });

  it("comes with the context's line saying which way the switch is set, as the app gives it", async () => {
    const { bridge, provider, user } = await renderApp();
    const switchOn = "Your mix_track changes are undo steps: Undo Claude's Mix Changes is on in SAW's Settings.\n";
    bridge.chatContext = async () => switchOn;

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(JSON.stringify(provider.requests[0].messages[0])).toContain("Your mix_track changes are undo steps: Undo Claude's Mix Changes is on in SAW's Settings.");
  });

  it("is that a plain quieter or louder is a track's fader, or the master volume for the whole song, and counts as the user asking", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const mixing = offeredTool(provider.requests[0], "mix_track").description;
    expect(mixing).toContain(
      'and 0 is silent. A plain "quieter" or "louder", "turn it down" or "turn it up", about a track means its fader, set here, not the velocity of the notes, and it counts as the user asking for it; about the whole song it means the master volume, with set_project.',
    );
    expect(mixing).not.toContain("which is for the user to ask for");
    const told = provider.requests[0].system;
    expect(told).toContain(
      'A plain "quieter" or "louder", "turn it down" or "turn it up", about a track means its fader, and it counts as the user asking for it; about the whole song it means the master volume.',
    );
  });
});

describe("the view Claude changes", () => {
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
  const BASS = 2;
  const withBass = () => createFakeBridge({ ...project, tracks: [...project.tracks, track(BASS, "Bass", { sound: "bass" })] });

  it("is the track showing, the Grid and the selection, as the user sees them at once", async () => {
    const looks: Script[] = [
      asks(viewCall("v1", { grid: "1/8", select: "bars", select_start_bar: 1, select_end_bar: 2 })),
      says("There."),
    ];
    const { provider, user } = await renderApp(looks);
    expect((screen.getByLabelText("Grid") as HTMLSelectElement).selectedOptions[0].textContent).toBe("1/16");

    await askClaude(user, "eighths, and select everything", "There.");

    expect((screen.getByLabelText("Grid") as HTMLSelectElement).selectedOptions[0].textContent).toBe("1/8");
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

    await askClaude(user, "show me the keys", "Here is the bass.");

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

    await askClaude(user, "zoom in on bar 2", "Bar 2.");
    const startOfBar1WithBothBarsInView = { clientX: GUTTER + 2, clientY: 10 };
    await addNoteByHand(screen.getByLabelText("Piano roll"), startOfBar1WithBothBarsInView);

    const added = bridge.commands.at(-1);
    expect(added).toMatchObject({ type: "addNote" });
    expect((added as { startTick: number }).startTick).toBe(BAR_TICKS);
  });

  it("selects exactly the note named by its position and pitch, which the user's next key acts on", async () => {
    const { bridge, provider, user } = await renderApp([asks(viewCall("v1", { select: "notes", select_notes: "2.1.000 A4" })), says("The A.")]);

    await askClaude(user, "select the A in bar 2", "The A.");

    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "v1", isError: false }] });
    await pressKey("Delete");
    expect(bridge.commands.at(-1)).toEqual({ type: "deleteNotes", notes: [{ clipId: high.clipId, noteId: high.noteId }] });
  });

  it("adds a note to the selection, and a transform of the selection then acts on every note selected", async () => {
    const transposeSelection: ToolCall = {
      id: "t1",
      name: "transform_notes",
      input: { target: "selection", track: null, start_bar: null, end_bar: null, operations: [{ operation: "transpose", semitones: 12, step: "none", count: null, velocity: null, percent: null }], extend: false, summary: "Up an octave." },
    };
    const { bridge, provider, user } = await renderApp([
      asks(viewCall("v1", { select: "notes", select_notes: "1.1.000 D3" })),
      asks(viewCall("v2", { select: "notes", select_notes: "2.1.000 A4", select_how: "add" })),
      asks(transposeSelection),
      says("Both up an octave."),
    ]);

    await askClaude(user, "select the D, add the A in bar 2 to that, and move them up an octave", "Both up an octave.");

    expect(provider.requests[2].messages.at(-1)).toMatchObject({
      role: "toolResults",
      results: [{ callId: "v2", isError: false, content: expect.stringContaining("1 note(s) added to the selection on \"Synth\"; Selected: 2 notes") }],
    });
    expect(bridge.transformCalls.map((request) => request.notes)).toEqual([[ref(low), ref(high)]]);
  });

  it("adds only on the track the call before showed, even before the editor has drawn it, so a selection never mixes tracks", async () => {
    const bassNote = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: 0, durationTicks: 960, velocity: 100, lyric: "" };
    const bridge = createFakeBridge({ ...project, tracks: [...project.tracks, track(BASS, "Bass", { sound: "bass" })], notes: [...project.notes, bassNote] });
    const { provider, user } = await renderApp(
      [
        asks(viewCall("v1", { track: "Bass", select: "bars", select_start_bar: 1, select_end_bar: 1 }), viewCall("v2", { select: "notes", select_notes: "1.1.000 D3", select_how: "add" })),
        says("The bass."),
      ],
      bridge,
    );

    await askClaude(user, "select the bass in bar 1 and add the D", "The bass.");

    expect(showing()).toBe("Bass");
    expect(screen.getByText("1 note selected")).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "v1", isError: false }, { callId: "v2", isError: true }] });
  });

  it("selects on the track it is asked to show, in one call", async () => {
    const bassNote = { clipId: 2, noteId: 1, trackId: BASS, pitch: 40, startTick: 0, durationTicks: 960, velocity: 100, lyric: "" };
    const bridge = createFakeBridge({
      ...project,
      tracks: [...project.tracks, track(BASS, "Bass", { sound: "bass" })],
      notes: [...project.notes, bassNote],
    });
    const { user } = await renderApp(
      [asks(viewCall("v1", { track: "Bass", select: "bars", select_start_bar: 1, select_end_bar: 1 })), says("The bass, bar 1.")],
      bridge,
    );

    await askClaude(user, "select the first bar of the bass", "The bass, bar 1.");

    expect(showing()).toBe("Bass");
    expect(screen.getByText("1 note selected")).toBeTruthy();
  });

  it("selects only the hat hits in the bars when asked for the hats, so the user's next key acts on them alone", async () => {
    const DRUMS = 3;
    const hit = (noteId: number, pitch: number, startTick: number) => ({ clipId: 3, noteId, trackId: DRUMS, pitch, startTick, durationTicks: 240, velocity: 100, lyric: "" });
    const [KICK, CLOSED_HAT, OPEN_HAT] = [PADS[0].pitch, PADS[6].pitch, PADS[7].pitch];
    const hats = [hit(2, CLOSED_HAT, 0), hit(3, OPEN_HAT, 480)];
    const bridge = createFakeBridge({
      ...project,
      tracks: [...project.tracks, track(DRUMS, "Drums", { sound: "drums" })],
      notes: [...project.notes, hit(1, KICK, 0), ...hats],
    });
    const { provider, user } = await renderApp(
      [
        asks(viewCall("v1", { track: "Drums", select: "bars", select_start_bar: 1, select_end_bar: 1, select_pitches: "closed-hat, open-hat" })),
        says("The hats."),
      ],
      bridge,
    );

    await askClaude(user, "select the hats in bar 1", "The hats.");

    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "v1", isError: false }] });
    await pressKey("Delete");
    expect(bridge.commands.at(-1)).toEqual({ type: "deleteNotes", notes: hats.map(({ clipId, noteId }) => ({ clipId, noteId })) });
  });

  it("selects only the notes that start in the last beat of a bar when asked for that beat, so the user's next key acts on them alone", async () => {
    const beat = project.ticksPerBeat;
    const quarter = (noteId: number, pitch: number, startTick: number) => ({ clipId: 2, noteId, trackId: BASS, pitch, startTick, durationTicks: beat, velocity: 100, lyric: "" });
    const lastBeat = [quarter(4, 43, 3 * beat), quarter(5, 47, 3 * beat + beat / 2)];
    const bridge = createFakeBridge({
      ...project,
      tracks: [...project.tracks, track(BASS, "Bass", { sound: "bass" })],
      notes: [...project.notes, quarter(1, 40, 0), quarter(2, 41, beat), quarter(3, 42, 2 * beat), ...lastBeat],
    });
    const { provider, user } = await renderApp(
      [
        asks(viewCall("v1", { track: "Bass", select: "bars", select_start_bar: 1, select_end_bar: 1, select_start_beat: 4, select_end_beat: 4 })),
        says("The last beat."),
      ],
      bridge,
    );

    await askClaude(user, "select the last beat of bar 1 of the bass", "The last beat.");

    expect(screen.getByText("2 notes selected")).toBeTruthy();
    expect(provider.requests[1].messages.at(-1)).toMatchObject({ role: "toolResults", results: [{ callId: "v1", isError: false }] });
    await pressKey("Delete");
    expect(bridge.commands.at(-1)).toEqual({ type: "deleteNotes", notes: lastBeat.map(({ clipId, noteId }) => ({ clipId, noteId })) });
  });

  describe("a clip Claude selects", () => {
    const BAR = project.ticksPerBar;
    const BARS = 4;
    const INTRO = 21;
    const VERSE = 22;
    const withBassClips = () =>
      createFakeBridge({
        ...project,
        lengthBars: BARS,
        lengthTicks: BARS * BAR,
        cycleRange: { startTick: 0, endTick: BARS * BAR },
        tracks: [
          ...project.tracks,
          track(BASS, "Bass", { sound: "bass", clips: [clipOverBars(INTRO, "Intro", 1, 1, BAR), clipOverBars(VERSE, "Verse", 3, 2, BAR)] }),
        ],
      });
    const selectedBlocks = () =>
      within(screen.getByRole("list", { name: "Clips" }))
        .queryAllByRole("listitem", { current: true })
        .map((block) => block.textContent);

    it("is the clip playing in the bar asked for, on the track named, which the user sees selected", async () => {
      const bridge = withBassClips();
      const { provider, user } = await renderApp(
        [asks(viewCall("v1", { track: "Bass", select: "clip", select_start_bar: 3, select_end_bar: 0 })), says("The verse.")],
        bridge,
      );

      await askClaude(user, "select the bass verse", "The verse.");

      expect(bridge.clipAtCalls).toEqual([{ trackId: BASS, tick: 2 * BAR }]);
      expect(showing()).toBe("Bass");
      expect(selectedBlocks()).toEqual(["Verse"]);
      expect(provider.requests[1].messages.at(-1)).toMatchObject({
        role: "toolResults",
        results: [{ callId: "v1", content: expect.stringContaining('The clip "Verse" on "Bass", bars 3 to 4, is selected'), isError: false }],
      });
    });

    it("is refused in clip_at's words at a bar with no clip, and nothing is selected", async () => {
      const bridge = withBassClips();
      const { provider, user } = await renderApp(
        [asks(viewCall("v1", { track: "Bass", select: "clip", select_start_bar: 2, select_end_bar: 0 })), says("No clip there.")],
        bridge,
      );

      await askClaude(user, "select the bass clip in bar 2", "No clip there.");

      expect(provider.requests[1].messages.at(-1)).toEqual({
        role: "toolResults",
        results: [{ callId: "v1", content: `nothing was changed: the fake core has no clip at tick ${BAR} of track ${BASS}`, isError: true }],
      });
      expect(showing()).toBe("Synth");
      expect(selectedBlocks()).toEqual([]);
    });

    it("is in what Claude is told with the next question, as is a clip the user selects", async () => {
      const bridge = withBassClips();
      const { user } = await renderApp(
        [
          asks(viewCall("v1", { track: "Bass", select: "clip", select_start_bar: 1, select_end_bar: 0 })),
          says("The intro."),
          says("The intro is selected."),
          says("The verse is selected."),
        ],
        bridge,
      );

      await askClaude(user, "select the bass intro", "The intro.");
      await askClaude(user, "what is selected?", "The intro is selected.");
      expect(bridge.contextCalls.at(-1)).toEqual({ clip: INTRO });

      await act(async () => {
        fireEvent.mouseDown(screen.getByRole("listitem", { name: "Verse, bars 3 to 4" }), { button: 0 });
      });
      await askClaude(user, "and now?", "The verse is selected.");
      expect(bridge.contextCalls.at(-1)).toEqual({ clip: VERSE });
    });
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

    await askClaude(user, "hide the other tracks", "I could not.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "b1", content: "nothing more was changed: the project is read-only", isError: true }],
    });
  });

  it("is not told to move the user's view or selection unasked, nor that it can play, record or undo", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const told = provider.requests[0].system;
    expect(told).toContain("Do not change the track showing or the selection unasked");
    expect(told).toContain("You cannot press play, record or stop, move the playhead, or undo and redo");
    expect(told).toContain("a take they record, a hummed one too, joins the track as ordinary notes, which you can read and change like any others");
    expect(told).toContain("On a drum track, voice records a beatbox: each hit lands as a drum note on the pad of the sound the user taught SAW");
    expect(told).toContain("they teach, move, split and rename them in View ▸ Teach Your Sounds, which shows them as a drum track, a kit and stacks");
    expect(told).not.toContain("Settings ▸ Beatbox");
    expect(told).toContain("how many hits their last beatbox take made");
    expect(told).toContain("by humming into the microphone (set_view record_input picks which, keys being the toolbar's Keyboard switch and voice its Voice switch, and set_view key_snap whether a hum snaps to the project's key)");
  });

  it("is told to Claude with each question: the Grid step, beside the track showing and the selection", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    const sent = provider.requests[0].messages[0];
    expect(sent).toMatchObject({ role: "user" });
    expect((sent as { text: string }).text).toContain("The user's Grid step is 1/16. Their editor has bars 1 to 2 in view.");
  });

  it("includes what R records, which the core is asked to save, and the Keys/Voice switch follows", async () => {
    const hums: Script[] = [asks(viewCall("r1", { record_input: "voice" })), says("R records your voice now.")];
    const bridge = withBass();
    const { provider, user } = await renderApp(hums, bridge);

    await askClaude(user, "let me hum the melody", "R records your voice now.");

    expect(bridge.recordInputCalls).toEqual(["voice"]);
    const voice = within(screen.getByRole("group", { name: "Record from" })).getByRole("button", { name: "Voice" });
    expect(voice.getAttribute("aria-pressed")).toBe("true");
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("R records the microphone: a hum on an instrument track, a beatbox on a drum track");
  });

  it("includes key snap, which the core is asked to save, and the Snap to key switch follows", async () => {
    const snaps: Script[] = [asks(viewCall("k1", { key_snap: "on" })), says("Your hums snap to the key now.")];
    const cMajor = { root: 0, scale: "major", pitchClasses: [0, 2, 4, 5, 7, 9, 11] };
    const bridge = createFakeBridge({ ...project, recordInput: "voice", key: cMajor });
    const { provider, user } = await renderApp(snaps, bridge);

    await askClaude(user, "keep my humming in the key", "Your hums snap to the key now.");

    expect(bridge.keySnapCalls).toEqual([true]);
    expect(screen.getByRole("button", { name: "Snap to key" }).getAttribute("aria-pressed")).toBe("true");
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("A hum's notes snap to the nearest note in the project's key");
  });

  it("includes the metronome, which the core is asked to save, and the Metronome switch follows", async () => {
    const clicks: Script[] = [asks(viewCall("m1", { metronome: "on" })), says("The metronome is on.")];
    const bridge = withBass();
    const { provider, user } = await renderApp(clicks, bridge);

    await askClaude(user, "give me a click", "The metronome is on.");

    expect(bridge.metronomeCalls).toEqual([true]);
    expect(screen.getByRole("button", { name: "Metronome" }).getAttribute("aria-pressed")).toBe("true");
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("The metronome is on: it clicks while playing or recording");
  });

  it("includes the count-in, which the core is asked to save, and the Count-in switch follows, off then on", async () => {
    const switches: Script[] = [
      asks(viewCall("c1", { count_in: "off" })),
      says("The count-in is off."),
      asks(viewCall("c2", { count_in: "on" })),
      says("The count-in is on."),
    ];
    const bridge = withBass();
    const { provider, user } = await renderApp(switches, bridge);
    const countIn = () => screen.getByRole("button", { name: "Count-in" }).getAttribute("aria-pressed");

    await askClaude(user, "no count-in please", "The count-in is off.");
    expect(bridge.countInCalls).toEqual([false]);
    expect(countIn()).toBe("false");
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("The count-in is off: R from stopped records at once");

    await askClaude(user, "count me in again", "The count-in is on.");
    expect(bridge.countInCalls).toEqual([false, true]);
    expect(countIn()).toBe("true");
  });

  it("leaves the count-in as it is when set_view asks for it unchanged", async () => {
    const leaves: Script[] = [asks(viewCall("c1", { metronome: "on", count_in: "unchanged" })), says("The metronome is on.")];
    const bridge = withBass();
    const { user } = await renderApp(leaves, bridge);

    await askClaude(user, "give me a click", "The metronome is on.");

    expect(bridge.countInCalls).toEqual([]);
    expect(screen.getByRole("button", { name: "Count-in" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("includes Snap, which the core is asked to save, and the Snap switch follows and sends the Grid step, on then off", async () => {
    const switches: Script[] = [
      asks(viewCall("c1", { record_snap: "on" })),
      says("Snap is on."),
      asks(viewCall("c2", { record_snap: "off" })),
      says("Snap is off."),
    ];
    const bridge = withBass();
    const { provider, user } = await renderApp(switches, bridge);
    const snap = () => screen.getByRole("button", { name: "Snap" }).getAttribute("aria-pressed");

    await askClaude(user, "snap my recordings to the grid", "Snap is on.");
    expect(bridge.recordSnapCalls).toEqual([true]);
    expect(snap()).toBe("true");
    expect(bridge.gridSteps).toEqual([240]);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("Snap is on: each pass recorded lands its notes' starts on the Grid step");

    await askClaude(user, "keep my timing", "Snap is off.");
    expect(bridge.recordSnapCalls).toEqual([true, false]);
    expect(snap()).toBe("false");
  });

  it("leaves Snap as it is when set_view asks for it unchanged", async () => {
    const leaves: Script[] = [asks(viewCall("c1", { metronome: "on", record_snap: "unchanged" })), says("The metronome is on.")];
    const bridge = withBass();
    const { user } = await renderApp(leaves, bridge);

    await askClaude(user, "give me a click", "The metronome is on.");

    expect(bridge.recordSnapCalls).toEqual([]);
    expect(screen.getByRole("button", { name: "Snap" }).getAttribute("aria-pressed")).toBe("false");
  });

  it("shows and hides the song map, which the core is asked to save, and the Song map switch follows", async () => {
    const switches: Script[] = [
      asks(viewCall("c1", { clips_strip: "on" })),
      says("The song map is showing."),
      asks(viewCall("c2", { clips_strip: "off" })),
      says("The song map is hidden."),
    ];
    const bridge = withBass();
    const { provider, user } = await renderApp(switches, bridge);
    const shown = () => screen.getByRole("button", { name: "Song map" }).getAttribute("aria-pressed");
    const mapShown = () => screen.queryByRole("region", { name: "Song map" }) !== null;
    expect(mapShown()).toBe(false);

    await askClaude(user, "show me the whole song", "The song map is showing.");
    expect(bridge.clipsShownCalls).toEqual([true]);
    expect(shown()).toBe("true");
    expect(mapShown()).toBe(true);
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("The song map shows above the piano roll");

    await askClaude(user, "hide the map", "The song map is hidden.");
    expect(bridge.clipsShownCalls).toEqual([true, false]);
    expect(shown()).toBe("false");
    expect(mapShown()).toBe(false);
  });

  it("switches every track between the sound menus and the plugin name buttons, which the core is asked to save, and the Sound menus switch follows", async () => {
    const switches: Script[] = [
      asks(viewCall("c1", { sound_menus: "on" })),
      says("The sound menus are showing."),
      asks(viewCall("c2", { sound_menus: "off" })),
      says("The name buttons are back."),
    ];
    const bridge = withBass();
    const { provider, user } = await renderApp(switches, bridge);
    const shown = () => screen.getByRole("button", { name: "Sound menus" }).getAttribute("aria-pressed");
    expect(shown()).toBe("false");

    await askClaude(user, "give me the old sound menus", "The sound menus are showing.");
    expect(bridge.soundMenusCalls).toEqual([true]);
    expect(shown()).toBe("true");
    expect(JSON.stringify(provider.requests[1].messages.at(-1))).toContain("Each track picks its sound from a menu, with Open plugin under it");

    await askClaude(user, "back to the name buttons", "The name buttons are back.");
    expect(bridge.soundMenusCalls).toEqual([true, false]);
    expect(shown()).toBe("false");
  });

  it("is told that the sound menus are set_view's to switch", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(provider.requests[0].system).toContain("set_view sound_menus picks, when the user asks, how each track shows its sound");
  });

  it("is told that the song map is set_view's to show or hide", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(provider.requests[0].system).toContain("set_view clips_strip shows or hides the song map, when the user asks");
  });

  it("is told that Snap is set_view's to switch, and that quantise tightens a take already recorded", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(provider.requests[0].system).toContain("set_view record_snap switches it when the user asks, and <project_context> says when it is on");
    expect(provider.requests[0].system).toContain("To tighten a take already recorded, use transform_notes' quantise.");
  });

  it("is told that the count-in is set_view's to switch, and that the context says when it is off", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(provider.requests[0].system).toContain("set_view count_in switches it when the user asks, and <project_context> says when it is off");
  });

  it("is told that the metronome is set_view's to switch, and that the context says when it is on", async () => {
    const { provider, user } = await renderApp();

    await askClaude(user, "I need a bass", "I added a bass track.");

    expect(provider.requests[0].system).toContain("set_view metronome switches it when the user asks, and <project_context> says when it is on");
  });

  it("includes the switches for other tracks' notes, which the core is asked to set", async () => {
    const hides: Script[] = [
      asks({ id: "b1", name: "set_notes_behind", input: { all: false, track: "Bass", on_others: null, others_here: false } }),
      says("Hidden."),
    ];
    const bridge = withBass();
    const { user } = await renderApp(hides, bridge);

    await askClaude(user, "hide the other tracks", "Hidden.");

    expect(bridge.othersShownCalls).toEqual([false]);
    expect(bridge.trackSettingCalls).toEqual([{ trackId: BASS, setting: { type: "showsOthers", on: false } }]);
  });
});

describe("Claude and buses", () => {
  it("makes, renames, routes to and deletes them through change_track, each a line on the reply's card", async () => {
    const { bridge, user } = await renderApp([
      asks(trackCall("b1", { operation: "add_bus", name: "Drums" })),
      asks(trackCall("b2", { operation: "route", track: "Synth", name: "Drums" })),
      asks(trackCall("b3", { operation: "rename_bus", track: "Drums", name: "Kit" })),
      asks(trackCall("b4", { operation: "route", track: "Synth", name: "" })),
      asks(trackCall("b5", { operation: "delete_bus", track: "Kit" })),
      says("The synth is back on Master and the bus is gone."),
    ]);

    await askClaude(user, "try the synth through a drums bus, then undo all that", "The synth is back on Master and the bus is gone.");

    expect(bridge.trackChanges).toEqual([
      { type: "addBus", name: "Drums" },
      { type: "route", track: "Synth", to: "Drums" },
      { type: "renameBus", bus: "Drums", name: "Kit" },
      { type: "route", track: "Synth", to: "" },
      { type: "deleteBus", bus: "Kit" },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      'Made the bus "Drums"',
      '"Synth" goes to the bus "Drums"',
      'Renamed the bus "Drums" to "Kit"',
      '"Synth" goes to Master',
      'Deleted the bus "Kit"',
    ]);
  });

  it("is told what the bus operations do and that a track goes to Master unless the track list names its bus", () => {
    expect(SYSTEM_PROMPT).toContain("add_bus makes a bus");
    expect(SYSTEM_PROMPT).toContain('never "Master", which is the master\'s own name');
    expect(SYSTEM_PROMPT).toContain('route sends a track to a bus by its name, or back to Master with name ""');
    expect(SYSTEM_PROMPT).toContain("deleting a bus sends its tracks to Master in the same step");
    expect(SYSTEM_PROMPT).toContain('The track list says "out to the bus');
  });

  it("is told that a muted bus silences its tracks' sends too", () => {
    expect(SYSTEM_PROMPT).toContain("A muted bus is silent in full: the tracks going to it are heard nowhere, their sends to other buses included");
  });
});

describe("a plugin Claude restarts", () => {
  it("is restarted through SAW, with no card, and Claude is given what SAW says of it", async () => {
    const { bridge, provider, user } = await renderApp([
      asks({ id: "r1", name: "restart_plugin", input: { track: "Synth" } }),
      says("I restarted the synth's plugin and it is running."),
    ]);

    await askClaude(user, "try the synth's plugin again", "I restarted the synth's plugin and it is running.");

    expect(bridge.restartPluginNamedCalls).toEqual(["Synth"]);
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "r1", content: bridge.restartPluginTold, isError: false }],
    });
  });

  it("is what Claude is told to do when a plugin <project_context> lists as not running is asked about or for", () => {
    expect(SYSTEM_PROMPT).toContain("lists the plugins that are not running");
    expect(SYSTEM_PROMPT).toContain("restart_plugin restarts them");
    expect(SYSTEM_PROMPT).toContain("a window of the plugin's own may be waiting for their answer");
  });
});

describe("Claude and sends", () => {
  const PLATE = "au:aufx:Plat:ACME";

  it("sets up reverb for a track: a bus, a reverb on it and a send, each a line on the reply's card, and Mix shows the bus and the send", async () => {
    const bridge = createFakeBridge({ ...project, arrangement: "mix" });
    const provider = createScriptedProvider(
      asks(trackCall("r1", { operation: "add_bus", name: "Reverb" })),
      asks(trackCall("r2", { operation: "add_effect", track: "Reverb", plugin: PLATE })),
      asks(trackCall("r3", { operation: "set_send", track: "Synth", name: "Reverb", amount: 25 })),
      says("The synth sends to a Reverb bus through your plate now."),
    );
    await renderLoadedInMix(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();

    await askClaude(user, "add some reverb to the synth", "The synth sends to a Reverb bus through your plate now.");

    expect(bridge.trackChanges).toEqual([
      { type: "addBus", name: "Reverb" },
      { type: "addEffect", track: "Reverb", plugin: PLATE },
      { type: "setSend", track: "Synth", to: "Reverb", amount: 25 },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      'Made the bus "Reverb"',
      `Added the effect "${PLATE}" to the bus "Reverb", in place 1`,
      '"Synth" sends 25% to the bus "Reverb"',
    ]);
    const mixer = within(screen.getByRole("region", { name: "Mixer" }));
    expect(mixer.getAllByRole("group", { name: /strip$/ }).map((strip) => strip.getAttribute("aria-label"))).toEqual(["Synth strip", "Reverb strip", "Master strip"]);
    const synthStrip = within(mixer.getByRole("group", { name: "Synth strip" }));
    expect(synthStrip.getByRole("slider", { name: "Synth: send to Reverb" }).getAttribute("aria-valuenow")).toBe("25");
  });

  it("changes a send, draws its curve and takes it off, by the bus in name", async () => {
    const { bridge, user } = await renderApp([
      asks(trackCall("s1", { operation: "add_bus", name: "Echo" })),
      asks(trackCall("s2", { operation: "set_send", track: "Synth", name: "Echo", amount: 25 })),
      asks(trackCall("s3", { operation: "set_send", track: "Synth", name: "Echo", amount: 40 })),
      asks(trackCall("s4", { operation: "set_curve", track: "Synth", setting: "send", name: "Echo", points: [{ at: "1", value: 0, bend: 0 }, { at: "3", value: 40, bend: 0 }] })),
      asks(trackCall("s5", { operation: "remove_send", track: "Synth", name: "Echo" })),
      says("Tried it, and took it off again."),
    ]);

    await askClaude(user, "try an echo send on the synth, swell it in, then take it off", "Tried it, and took it off again.");

    expect(bridge.trackChanges.slice(1)).toEqual([
      { type: "setSend", track: "Synth", to: "Echo", amount: 25 },
      { type: "setSend", track: "Synth", to: "Echo", amount: 40 },
      { type: "setCurve", track: "Synth", setting: "send", to: "Echo", place: 0, points: [{ at: "1", value: 0, bend: 0 }, { at: "3", value: 40, bend: 0 }] },
      { type: "removeSend", track: "Synth", to: "Echo" },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent).slice(1)).toEqual([
      '"Synth" sends 25% to the bus "Echo"',
      '"Synth" sends 40% to the bus "Echo" (it sent 25%)',
      'Send to "Echo" curve on "Synth": 0% at 1.1.000 → 40% at 3.1.000',
      '"Synth" no longer sends to the bus "Echo" (it sent 40%)',
    ]);
  });

  it("hears a send that would loop back refused in the core's words, with no card", async () => {
    const bridge = createFakeBridge(project);
    bridge.refuseTrackChange = 'nothing was changed: a send from "Reverb" to "Echo" would make a loop: "Echo" already reaches "Reverb" through "Echo" → "Reverb"';
    const { provider, user } = await renderApp(
      [asks(trackCall("l1", { operation: "set_send", track: "Reverb", name: "Echo", amount: 20 })), says("That would loop, so I left it.")],
      bridge,
    );

    await askClaude(user, "send the reverb to the echo", "That would loop, so I left it.");

    expect(provider.requests[1].messages.at(-1)).toEqual({
      role: "toolResults",
      results: [{ callId: "l1", content: bridge.refuseTrackChange, isError: true }],
    });
    expect(screen.queryByRole("group", { name: "Project changed" })).toBeNull();
  });

  it("sets up reverb through SAW's Reverb when no reverb plugin is found: a bus, SAW's Reverb on it all wet, and a send, each a line on the card", async () => {
    const bridge = createFakeBridge({ ...project, arrangement: "mix" });
    const provider = createScriptedProvider(
      asks(trackCall("w1", { operation: "add_bus", name: "Reverb" })),
      asks(trackCall("w2", { operation: "add_effect", track: "Reverb", plugin: SAWS_REVERB })),
      asks(trackCall("w3", { operation: "set_plugin_controls", track: "Reverb", amount: 1, controls: "Mix 100" })),
      asks(trackCall("w4", { operation: "set_send", track: "Synth", name: "Reverb", amount: 25 })),
      says("The synth sends to a Reverb bus through SAW's Reverb now."),
    );
    await renderLoadedInMix(<App bridge={bridge} createProvider={() => provider} />);
    const user = userEvent.setup();

    await askClaude(user, "add some reverb to the synth", "The synth sends to a Reverb bus through SAW's Reverb now.");

    expect(bridge.trackChanges).toEqual([
      { type: "addBus", name: "Reverb" },
      { type: "addEffect", track: "Reverb", plugin: SAWS_REVERB },
      { type: "setPluginControls", track: "Reverb", place: 1, controls: "Mix 100" },
      { type: "setSend", track: "Synth", to: "Reverb", amount: 25 },
    ]);
    expect(within(await card()).getAllByRole("list").map((change) => change.textContent)).toEqual([
      'Made the bus "Reverb"',
      `Added the effect "${SAWS_REVERB}" to the bus "Reverb", in place 1`,
      `Controls of "${SAWS_REVERB}" on "Reverb": Mix 100`,
      '"Synth" sends 25% to the bus "Reverb"',
    ]);
    const mixer = within(screen.getByRole("region", { name: "Mixer" }));
    expect(mixer.getByRole("slider", { name: "Synth: send to Reverb" }).getAttribute("aria-valuenow")).toBe("25");
  });

  it("is told to use a reverb plugin SAW found before SAW's own Reverb, and to set SAW's Reverb all wet on a send bus", () => {
    expect(SYSTEM_PROMPT).toContain("For reverb, use a reverb plugin not by SAW when SAW has found one, even while it is still looking for more, and SAW's own Reverb only when it has found none so far.");
    expect(SYSTEM_PROMPT).toContain('set its Mix to 100 with set_plugin_controls: the bus\'s name in track, the effect\'s place in amount, and "Mix 100" in controls');
    expect(SYSTEM_PROMPT).toContain("naming the reverb you used");
  });

  it("is told how to give reverb or delay through a bus and sends, and to say so when no delay plugin is found", () => {
    expect(SYSTEM_PROMPT).toContain("change_track's set_send has the track or bus in track send amount, 0 to 100, to the bus in name");
    expect(SYSTEM_PROMPT).toContain("a send that would come back round to the strip sending is refused as a loop");
    expect(SYSTEM_PROMPT).toContain("send it to a bus that already has a reverb (or a delay) among its effects");
    expect(SYSTEM_PROMPT).toContain('make one named for it (add_bus with name "Reverb" or "Delay", or "Reverb Bus" or "Delay Bus" when a track already has that name), put one of the effect plugins SAW has found on it with add_effect');
    expect(SYSTEM_PROMPT).toContain("A name in track is read as a track's first");
    expect(SYSTEM_PROMPT).toContain("When SAW has found no delay effect plugin, or is still looking for plugins, say so plainly and make no bus and no send for a delay");
    expect(SYSTEM_PROMPT).toContain("A bus takes effects as a track does");
    expect(SYSTEM_PROMPT).toContain("A send's curve is set_curve or change_point with setting send");
    expect(SYSTEM_PROMPT).not.toContain("You cannot yet change a bus's fader, mute, solo, pan or effects");
  });
});
