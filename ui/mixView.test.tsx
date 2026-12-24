import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import type { PluginsView, ProjectView } from "./bridge";
import { bus, createFakeBridge, track } from "./testing/fakeBridge";
import { shownAsEdited } from "./testing/projectTitle";
import { renderLoaded, renderLoadedInMix } from "./testing/renderLoaded";
import { project, useFixedRollSize } from "./testing/rollFixture";
import { declares } from "./testing/themeRules";

beforeEach(useFixedRollSize);
afterEach(cleanup);

const LOWPASS = { id: "au:aufx:lpas:appl", name: "AULowpass", maker: "Apple", kind: "Filter", drawn: false } as const;
const DELAY = { id: "au:aufx:dely:appl", name: "AUDelay", maker: "Apple", kind: "Delay", drawn: false } as const;
const found: PluginsView = { scanning: false, found: [], effects: [LOWPASS, DELAY], notRunning: [] };

const twoTracks: ProjectView = {
  ...project,
  tracks: [track(1, "Synth", { effects: [LOWPASS.id] }), track(2, "Bass", { sound: "bass", volume: 0.4 })],
};

async function renderApp(start: ProjectView = twoTracks) {
  const bridge = createFakeBridge(start);
  bridge.pluginsView = found;
  await (start.arrangement === "mix" ? renderLoadedInMix : renderLoaded)(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const mixer = () => screen.queryByRole("region", { name: "Mixer" });
const strips = () => within(mixer()!).getAllByRole("group", { name: /strip$/ });
const strip = (name: string) => within(mixer()!).getByRole("group", { name: `${name} strip` });
const trackList = () => screen.queryByRole("navigation", { name: "Tracks" });
const pianoRoll = () => document.querySelector("[aria-label=\"Piano roll\"]");
const songMap = () => screen.queryByRole("region", { name: "Song map" });

async function inMix(app: Awaited<ReturnType<typeof renderApp>>) {
  act(() => app.bridge.chooseArrangementFromMenu("mix"));
  await waitFor(() => expect(mixer()).not.toBeNull());
}

describe("Write and Mix", () => {
  it("opens in Write: the track list and the piano roll, with no strips", async () => {
    await renderApp();

    expect(trackList()).not.toBeNull();
    expect(pianoRoll()).not.toBeNull();
    expect(mixer()).toBeNull();
  });

  it("shows Mix when ⌘2 is chosen: the song map above a strip for each track, then Master at the right end, and no track list or piano roll", async () => {
    const app = await renderApp();

    await inMix(app);

    expect(app.bridge.arrangementCalls).toEqual(["mix"]);
    expect(strips().map((each) => each.getAttribute("aria-label"))).toEqual(["Synth strip", "Bass strip", "Master strip"]);
    expect(songMap()).not.toBeNull();
    expect(trackList()).toBeNull();
    expect(pianoRoll()).toBeNull();
    expect(shownAsEdited()).toBe(false);
  });

  it("leaves the notes alone when a note key is pressed in Mix, where the piano roll is not shown", async () => {
    const app = await renderApp();
    await app.user.keyboard("{Meta>}a{/Meta}");
    await inMix(app);

    await app.user.keyboard("{Backspace}{ArrowUp}{Meta>}x{/Meta}{Meta>}d{/Meta}");

    expect(app.bridge.commands).toEqual([]);
  });

  it("goes back to Write when ⌘1 is chosen", async () => {
    const app = await renderApp();
    await inMix(app);

    act(() => app.bridge.chooseArrangementFromMenu("write"));

    await waitFor(() => expect(mixer()).toBeNull());
    expect(trackList()).not.toBeNull();
    expect(pianoRoll()).not.toBeNull();
  });

  it("opens in Mix when SAW was last left in Mix", async () => {
    await renderApp({ ...twoTracks, arrangement: "mix" });

    expect(mixer()).not.toBeNull();
    expect(trackList()).toBeNull();
  });
});

describe("a track's strip", () => {
  it("dims all but M and S when its track is muted, as a muted track's head does in Write", async () => {
    await renderApp({ ...twoTracks, arrangement: "mix", tracks: [twoTracks.tracks[0], { ...twoTracks.tracks[1], muted: true }] });

    expect(strip("Bass").classList.contains("is-muted")).toBe(true);
    expect(strip("Synth").classList.contains("is-muted")).toBe(false);
    expect(within(strip("Bass")).getByRole("button", { name: "Bass: mute" }).closest(".mix-strip > *")?.classList.contains("mix-strip-switches")).toBe(true);
    expect(declares(".mix-strip.is-muted > :not(.mix-strip-switches)", "opacity", "0.5")).toBe(true);
  });

  it("reads top to bottom like a mixer: effect slots, pan, the fader with its meter, its level, mute and solo, and the name at the foot", async () => {
    const app = await renderApp();
    await inMix(app);
    const synth = within(strip("Synth"));

    const topToBottom = [
      synth.getByRole("list", { name: "Synth: effects" }),
      synth.getByRole("combobox", { name: "Synth: add an effect" }),
      synth.getByRole("slider", { name: "Synth: pan" }),
      synth.getByRole("slider", { name: "Synth: volume" }),
      synth.getByRole("meter", { name: "Synth: level" }),
      synth.getByText("0.0 dB"),
      synth.getByRole("button", { name: "Synth: mute" }),
      synth.getByRole("button", { name: "Synth: solo" }),
      synth.getByRole("button", { name: "Synth" }),
    ];

    topToBottom.slice(1).forEach((below, at) => {
      expect(topToBottom[at].compareDocumentPosition(below) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });
  });

  it("offers more effects from a + slot below its effects", async () => {
    const app = await renderApp();
    await inMix(app);

    expect(within(strip("Bass")).getByRole("option", { name: "+", selected: true })).not.toBeNull();
  });

  it("has all its controls: its effects and their menu, pan, its fader and meter, mute and solo", async () => {
    const app = await renderApp();
    await inMix(app);
    const synth = strip("Synth");

    expect(within(within(synth).getByRole("list", { name: "Synth: effects" })).getAllByRole("listitem")[0].textContent).toContain("AULowpass (Apple)");
    within(synth).getByRole("combobox", { name: "Synth: add an effect" });
    within(synth).getByRole("slider", { name: "Synth: pan" });
    within(synth).getByRole("slider", { name: "Synth: volume" });
    within(synth).getByRole("meter", { name: "Synth: level" });
    within(synth).getByRole("button", { name: "Synth: solo" });
    within(synth).getByRole("button", { name: "Synth: mute" });
  });

  it("changes its own track: mute, solo and an effect added from its empty slot", async () => {
    const app = await renderApp();
    await inMix(app);
    const bass = strip("Bass");

    await app.user.click(within(bass).getByRole("button", { name: "Bass: mute" }));
    await app.user.click(within(bass).getByRole("button", { name: "Bass: solo" }));
    await app.user.selectOptions(within(bass).getByRole("combobox", { name: "Bass: add an effect" }), "AUDelay (Apple)");

    expect(app.bridge.trackSettingCalls).toEqual([
      { trackId: 2, setting: { type: "muted", on: true } },
      { trackId: 2, setting: { type: "soloed", on: true } },
    ]);
    expect(app.bridge.commands).toEqual([{ type: "addEffect", of: { strip: "track", track: 2 }, pluginId: DELAY.id }]);
  });

  it("has an upright fader that reads in dB, under it and to a screen reader", async () => {
    const app = await renderApp();
    await inMix(app);
    const fader = within(strip("Bass")).getByRole("slider", { name: "Bass: volume" });

    expect(fader.getAttribute("aria-orientation")).toBe("vertical");
    expect(fader.getAttribute("aria-valuetext")).toBe("\u221215.9 dB");
    within(strip("Bass")).getByText("\u221215.9 dB");
  });

  it("moves its fader with the arrow keys, as before", async () => {
    const app = await renderApp();
    await inMix(app);

    within(strip("Bass")).getByRole("slider", { name: "Bass: volume" }).focus();
    await app.user.keyboard("{ArrowUp}");

    await waitFor(() => expect(app.bridge.trackSettingCalls).toEqual([{ trackId: 2, setting: { type: "volume", volume: 0.41 } }]));
  });

  it("names the track, and a click on the name goes back to Write with that track in the piano roll", async () => {
    const app = await renderApp();
    await inMix(app);

    await app.user.click(within(strip("Bass")).getByRole("button", { name: "Bass" }));

    await waitFor(() => expect(mixer()).toBeNull());
    expect(app.bridge.arrangementCalls).toEqual(["mix", "write"]);
    expect(await screen.findByRole("button", { name: "Bass", current: true })).not.toBeNull();
  });
});

describe("an effect's slot in its strip", () => {
  it("opens the effect from its name", async () => {
    const app = await renderApp();
    await inMix(app);

    await app.user.click(within(strip("Synth")).getByRole("button", { name: "Synth: open effect 1, AULowpass (Apple)" }));

    expect(app.bridge.openEffectWindowCalls).toEqual([[{ strip: "track", track: 1 }, 0]]);
  });

  it("takes the effect off with its remove button", async () => {
    const app = await renderApp();
    await inMix(app);

    await app.user.click(within(strip("Synth")).getByRole("button", { name: "Synth: remove effect 1, AULowpass (Apple)" }));

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "removeEffect", of: { strip: "track", track: 1 }, place: 0 }]));
  });

  it("says when the effect is missing, and can still take it off", async () => {
    const app = await renderApp();
    act(() => app.bridge.changePlugins({ ...found, notRunning: [{ of: { strip: "track", track: 1 }, effect: 0, state: "missing" }] }));
    await inMix(app);
    const synth = within(strip("Synth"));

    const missing = await waitFor(() => synth.getByRole("status", { name: "Synth: effect 1, AULowpass (Apple), missing" }));
    expect(missing.textContent).toContain("Missing");
    expect(synth.queryByRole("button", { name: "Synth: open effect 1, AULowpass (Apple)" })).toBeNull();
    synth.getByRole("button", { name: "Synth: remove effect 1, AULowpass (Apple)" });
  });

  it("says when the effect is still starting or took too long, and offers Restart in the slot for the late one", async () => {
    const app = await renderApp();
    const synthEffect = { of: { strip: "track", track: 1 }, effect: 0 } as const;
    act(() => app.bridge.changePlugins({ ...found, notRunning: [{ ...synthEffect, state: "starting" }] }));
    await inMix(app);
    const synth = within(strip("Synth"));
    const starting = await waitFor(() => synth.getByRole("status", { name: "Synth: effect 1, AULowpass (Apple), starting" }));
    expect(starting.textContent).toContain("Starting…");

    act(() => app.bridge.changePlugins({ ...found, notRunning: [{ ...synthEffect, state: "late" }] }));
    const late = await waitFor(() => synth.getByRole("status", { name: "Synth: effect 1, AULowpass (Apple), did not start" }));
    expect(late.textContent).toContain("Didn't start");
    await app.user.click(synth.getByRole("button", { name: "Synth: restart effect 1, AULowpass (Apple)" }));

    expect(app.bridge.restartPluginCalls).toEqual([{ strip: "track", track: 1 }]);
  });
});

describe("an effect's On switch in its strip", () => {
  it("switches it off as one edit", async () => {
    const app = await renderApp();
    await inMix(app);

    await app.user.click(within(strip("Synth")).getByRole("button", { name: "Synth: switch effect 1, AULowpass (Apple)" }));

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "switchEffect", of: { strip: "track", track: 1 }, place: 0, on: false }]));
  });
});

describe("an effect dragged between strips", () => {
  it("moves onto the strip it is dropped on, last among its effects, as one edit", async () => {
    const app = await renderApp();
    await inMix(app);
    const lowpass = within(strip("Synth")).getAllByRole("listitem")[0];

    fireEvent.dragStart(lowpass);
    fireEvent.dragOver(strip("Bass"));
    fireEvent.drop(strip("Bass"));

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "moveEffect", of: { strip: "track", track: 1 }, place: 0, onto: { strip: "track", track: 2 }, toPlace: 0 }]));
  });

  it("goes last on its own strip when dropped there, and a drop with nothing carried does nothing", async () => {
    const app = await renderApp({ ...twoTracks, tracks: [track(1, "Synth", { effects: [LOWPASS.id, DELAY.id] }), twoTracks.tracks[1]] });
    await inMix(app);

    fireEvent.drop(strip("Bass"));
    fireEvent.dragStart(within(strip("Synth")).getAllByRole("listitem")[0]);
    fireEvent.drop(strip("Synth"));

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "moveEffect", of: { strip: "track", track: 1 }, place: 0, onto: { strip: "track", track: 1 }, toPlace: 1 }]));
  });

  it("can be dragged only in Mix: a track head's effects are not draggable", async () => {
    await renderApp();

    expect(within(screen.getByRole("list", { name: "Synth: effects" })).getAllByRole("listitem")[0].getAttribute("draggable")).toBe("false");
  });
});

describe("the Master strip", () => {
  it("stays outside the strips that scroll, at their right, while the track strips and buses scroll", async () => {
    const app = await renderApp({ ...twoTracks, buses: [bus(7, "Drum Bus")] });
    await inMix(app);
    const scrolled = within(mixer()!).getByRole("group", { name: "Strips" });

    expect(scrolled.contains(strip("Synth"))).toBe(true);
    expect(scrolled.contains(strip("Drum Bus"))).toBe(true);
    expect(scrolled.contains(strip("Master"))).toBe(false);
    expect(strips().at(-1)).toBe(strip("Master"));
  });

  it("holds the master volume", async () => {
    const app = await renderApp();
    await inMix(app);

    within(strip("Master")).getByRole("slider", { name: "Master: volume" });
  });

  it("give the master an upright fader in dB, like a track's", async () => {
    const app = await renderApp();
    await inMix(app);
    const master = within(strip("Master")).getByRole("slider", { name: "Master: volume" });

    expect(master.getAttribute("aria-orientation")).toBe("vertical");
    expect(master.getAttribute("aria-valuetext")).toBe("0.0 dB");
  });

  it("give the master a meter for each side beside its fader, silent until the engine reports it", async () => {
    const app = await renderApp();
    await inMix(app);
    const master = strip("Master");
    const side = (name: string) => within(master).getByRole("meter", { name: `Master ${name}: level` });

    expect([side("left"), side("right")].map((meter) => meter.getAttribute("aria-valuetext"))).toEqual(["silent", "silent"]);
    expect([side("left"), side("right")].every((meter) => meter.closest(".fader-zone") !== null && meter.classList.contains("is-upright"))).toBe(true);

    await act(async () =>
      app.bridge.emitMasterLevel([
        { side: "left", level: 1, clipped: true },
        { side: "right", level: 0.5, clipped: false },
      ]),
    );
    expect([side("left"), side("right")].map((meter) => meter.getAttribute("aria-valuetext"))).toEqual(["clipping", "-6 dB"]);
    expect(side("left").classList.contains("is-clipped")).toBe(true);
  });
});

describe("the Master strip's effect slots", () => {
  const withMasterEffects: ProjectView = { ...twoTracks, masterEffects: [LOWPASS.id, DELAY.id], masterEffectsOn: [true, false] };
  const master = () => within(strip("Master"));

  it("reads top to bottom like a track's strip: its effect slots, the + slot, then the fader, and the name at the foot", async () => {
    const app = await renderApp(withMasterEffects);
    await inMix(app);

    const topToBottom = [
      master().getByRole("list", { name: "Master: effects" }),
      master().getByRole("combobox", { name: "Master: add an effect" }),
      master().getByRole("slider", { name: "Master: volume" }),
      master().getByText("Master"),
    ];

    topToBottom.slice(1).forEach((below, at) => {
      expect(topToBottom[at].compareDocumentPosition(below) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });
    expect(within(master().getByRole("list", { name: "Master: effects" })).getAllByRole("listitem").map((slot) => slot.textContent)).toEqual([
      expect.stringContaining("AULowpass (Apple)"),
      expect.stringContaining("AUDelay (Apple)"),
    ]);
  });

  it("shows each effect's switch as a track's slot does, on or off", async () => {
    const app = await renderApp(withMasterEffects);
    await inMix(app);

    expect(master().getByRole("button", { name: "Master: switch effect 1, AULowpass (Apple)" }).getAttribute("aria-pressed")).toBe("true");
    expect(master().getByRole("button", { name: "Master: switch effect 2, AUDelay (Apple)" }).getAttribute("aria-pressed")).toBe("false");
  });

  it("adds an effect to the master from its + slot, as one edit", async () => {
    const app = await renderApp();
    await inMix(app);

    await app.user.selectOptions(master().getByRole("combobox", { name: "Master: add an effect" }), "AUDelay (Apple)");

    expect(app.bridge.commands).toEqual([{ type: "addEffect", of: { strip: "master" }, pluginId: DELAY.id }]);
  });

  it("opens, switches and takes off the master's effects, each in its own place", async () => {
    const app = await renderApp(withMasterEffects);
    await inMix(app);

    await app.user.click(master().getByRole("button", { name: "Master: open effect 1, AULowpass (Apple)" }));
    await app.user.click(master().getByRole("button", { name: "Master: switch effect 2, AUDelay (Apple)" }));
    await app.user.click(master().getByRole("button", { name: "Master: remove effect 1, AULowpass (Apple)" }));

    expect(app.bridge.openEffectWindowCalls).toEqual([[{ strip: "master" }, 0]]);
    await waitFor(() =>
      expect(app.bridge.commands).toEqual([
        { type: "switchEffect", of: { strip: "master" }, place: 1, on: true },
        { type: "removeEffect", of: { strip: "master" }, place: 0 },
      ]),
    );
  });

  it("says when a master effect is missing, and can still take it off", async () => {
    const app = await renderApp(withMasterEffects);
    act(() => app.bridge.changePlugins({ ...found, notRunning: [{ of: { strip: "master" }, effect: 1, state: "missing" }] }));
    await inMix(app);

    await waitFor(() => master().getByRole("status", { name: "Master: effect 2, AUDelay (Apple), missing" }));
    expect(master().queryByRole("button", { name: "Master: open effect 2, AUDelay (Apple)" })).toBeNull();
    master().getByRole("button", { name: "Master: remove effect 2, AUDelay (Apple)" });
    master().getByRole("button", { name: "Master: open effect 1, AULowpass (Apple)" });
  });

  it("offers Restart in a missing master effect's slot, which restarts the Master's effects", async () => {
    const app = await renderApp(withMasterEffects);
    act(() => app.bridge.changePlugins({ ...found, notRunning: [{ of: { strip: "master" }, effect: 1, state: "missing" }] }));
    await inMix(app);

    await app.user.click(await waitFor(() => master().getByRole("button", { name: "Master: restart effect 2, AUDelay (Apple)" })));

    expect(app.bridge.restartPluginCalls).toEqual([{ strip: "master" }]);
  });

  it("moves an effect dragged onto the Master strip last among its effects, as one edit", async () => {
    const app = await renderApp(withMasterEffects);
    await inMix(app);

    fireEvent.dragStart(within(master().getByRole("list", { name: "Master: effects" })).getAllByRole("listitem")[0]);
    fireEvent.dragOver(strip("Master"));
    fireEvent.drop(strip("Master"));

    await waitFor(() => expect(app.bridge.commands).toEqual([{ type: "moveEffect", of: { strip: "master" }, place: 0, onto: { strip: "master" }, toPlace: 1 }]));
  });

  it("keeps the master's effects on the master: none goes onto a track, and no track's effect onto the master", async () => {
    const app = await renderApp(withMasterEffects);
    await inMix(app);

    fireEvent.dragStart(within(master().getByRole("list", { name: "Master: effects" })).getAllByRole("listitem")[0]);
    fireEvent.drop(strip("Bass"));
    fireEvent.dragStart(within(strip("Synth")).getAllByRole("listitem")[0]);
    fireEvent.drop(strip("Master"));

    await new Promise((settled) => setTimeout(settled, 0));
    expect(app.bridge.commands).toEqual([]);
  });
});

describe("the Master row in Write", () => {
  const withMasterEffects: ProjectView = { ...twoTracks, masterEffects: [LOWPASS.id], masterEffectsOn: [false] };
  const masterRow = () => within(screen.getByRole("group", { name: "Master" }));

  it("lists the master's effects under its volume, each to open, switch or take off, and adds one from its menu", async () => {
    const app = await renderApp(withMasterEffects);

    expect(masterRow().getByRole("button", { name: "Master: switch effect 1, AULowpass (Apple)" }).getAttribute("aria-pressed")).toBe("false");
    await app.user.click(masterRow().getByRole("button", { name: "Master: open effect 1, AULowpass (Apple)" }));
    await app.user.click(masterRow().getByRole("button", { name: "Master: switch effect 1, AULowpass (Apple)" }));
    await app.user.selectOptions(masterRow().getByRole("combobox", { name: "Master: add an effect" }), "AUDelay (Apple)");

    expect(app.bridge.openEffectWindowCalls).toEqual([[{ strip: "master" }, 0]]);
    await waitFor(() =>
      expect(app.bridge.commands).toEqual([
        { type: "switchEffect", of: { strip: "master" }, place: 0, on: true },
        { type: "addEffect", of: { strip: "master" }, pluginId: DELAY.id },
      ]),
    );
  });
});
