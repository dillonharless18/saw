import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { clipOverBars, emptyProject, MASTER_AT_REST, REST_VOLUME, track } from "./testing/fakeBridge";
import { SOUNDS } from "./testing/fakeSounds";
import { AUDIO } from "./bridge";
import { TrackList, type TrackListProps } from "./TrackList";
import { TRACK_HEADS_ALL_SHOWN } from "./trackHeads";
import { TRACK_COLOURS, colourWords } from "./trackColours";
import { SYNTHESIZER_V_PLUGIN, VOCALOID_PLUGIN } from "./testing/singerPlugins";
import { declares } from "./testing/themeRules";
import { chooseFromTrackMenu, openTrackMenu, queryTrackHeadSwitch, queryTrackMenuItem, trackHeadSwitch, trackMenuItem } from "./testing/trackMenu";

afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const BAR = emptyProject.ticksPerBar;

function renderList(props: Partial<TrackListProps> = {}) {
  const calls = {
    onPick: vi.fn(),
    onAdd: vi.fn(),
    onRename: vi.fn(async () => true),
    onDuplicate: vi.fn(),
    onColour: vi.fn(),
    onKeepAiOut: vi.fn(),
    onMove: vi.fn(async () => {}),
    onSound: vi.fn<TrackListProps["onSound"]>(),
    onGlide: vi.fn(),
    onOpenPlugin: vi.fn(),
    onRestartPlugin: vi.fn(),
    onOpenSound: vi.fn(),
    effectActions: { onEffect: vi.fn(), onOpen: vi.fn(), onRemove: vi.fn(), onSwitch: vi.fn(), onRestart: vi.fn() },
    onDelete: vi.fn(),
    onExport: vi.fn(),
    onBounce: vi.fn(),
    onTrackSetting: vi.fn(async () => {}),
    onOthersShown: vi.fn(),
    onClipsShown: vi.fn(),
    onSoundMenus: vi.fn(),
  };
  const all: TrackListProps = {
    tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })],
    shown: SYNTH,
    selected: [SYNTH],
    othersShown: true,
    clipsShown: false,
    soundMenus: false,
    trackHeads: TRACK_HEADS_ALL_SHOWN,
    restVolume: REST_VOLUME,
    playheadTick: 0,
    levels: [],
    masterLevel: [],
    proposed: [],
    sounds: SOUNDS,
    plugins: { scanning: false, found: [], effects: [], notRunning: [] },
    master: { volume: MASTER_AT_REST, onVolume: async () => {}, onDragStart: () => {}, onDragEnd: () => {} },
    masterEffects: { chain: { name: "Master", effects: [] }, actions: { onEffect: () => {}, onOpen: () => {}, onRemove: () => {}, onSwitch: () => {}, onRestart: () => {} } },
    sliders: { onPan: async () => {}, onDragStart: () => {}, onDragEnd: () => {} },
    ...calls,
    ...props,
  };
  const view = render(<TrackList {...all} />);
  return { ...calls, ...view, rerender: (more: Partial<TrackListProps>) => view.rerender(<TrackList {...all} {...more} />) };
}

const rowOf = (name: string) => screen.getByRole("button", { name }).closest("li") as HTMLElement;
const inRow = (name: string) => within(rowOf(name));
const lineOf = (element: Element) => element.closest("li > *") as HTMLElement;
const comesBefore = (first: Element, second: Element) => Boolean(first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING);

async function renameFromKeys(name: string) {
  screen.getByRole("button", { name }).focus();
  await userEvent.setup().keyboard("{F2}");
}

describe("one track's block", () => {
  it("heads the track with its fold arrow, its name, M, S and Keep AI Out on the first line", () => {
    renderList({ proposed: [BASS], clipsShown: true });

    const [fold, head] = Array.from(rowOf("Bass").children) as HTMLElement[];
    expect(fold.getAttribute("aria-label")).toBe("Bass: all controls");
    expect(head.className).toBe("track-head");
    expect(within(head).getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent)).toEqual([
      "Bass",
      "Bass: mute",
      "Bass: solo",
      "Bass: keep AI out",
    ]);
    expect(within(head).queryByRole("combobox")).toBeNull();
  });

  it("puts the sound menu and the Effects menu together on the next line", () => {
    renderList({ soundMenus: true });

    const sound = inRow("Bass").getByRole("combobox", { name: "Bass: sound" });
    const effects = inRow("Bass").getByRole("combobox", { name: "Bass: add an effect" });
    expect(lineOf(sound)).toBe(lineOf(effects));
    expect(lineOf(sound).className).toBe("track-menus");
    expect(lineOf(sound).previousElementSibling?.className).toBe("track-head");
  });

  it("puts an audio track's kind on that line in place of the sound menu", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: AUDIO })] });

    const effects = inRow("Bass").getByRole("combobox", { name: "Bass: add an effect" });
    expect(lineOf(effects).textContent).toContain("Audio");
  });

  it("gives Vol a line of its own, and puts the Pan knob, and nothing else, on the line under it", () => {
    renderList();
    const mix = screen.getByRole("group", { name: "Bass: mix" });
    const toolsLine = within(mix.nextElementSibling as HTMLElement);

    expect(within(mix).getAllByRole("slider").map((slider) => slider.getAttribute("aria-label"))).toEqual(["Bass: volume"]);
    expect(toolsLine.getAllByRole("slider").map((slider) => slider.getAttribute("aria-label"))).toEqual(["Bass: pan"]);
    expect(toolsLine.queryAllByRole("button")).toEqual([]);
  });

  it("keeps Duplicate and Delete off the head, for its menu", () => {
    renderList();

    const names = inRow("Bass").getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent ?? "");
    expect(names.filter((name) => /Duplicate|Delete/i.test(name))).toEqual([]);
  });

  it("puts the two switches for other tracks' notes on a line of their own under the knobs, after the word Notes", () => {
    renderList();
    const toolsLine = screen.getByRole("group", { name: "Bass: mix" }).nextElementSibling;

    const behind = inRow("Bass").getByRole("group", { name: "Bass: other tracks’ notes" });
    expect(behind.previousElementSibling).toBe(toolsLine);
    expect(Array.from(behind.children, (part) => part.textContent)).toEqual(["Notes", "On others", "Others here"]);
    expect(behind.firstElementChild?.getAttribute("aria-hidden")).toBe("true");
  });

  it("shows a track's two switches on its head as on or off, and flips one with a click", () => {
    const { onTrackSetting } = renderList({ tracks: [track(SYNTH, "Synth", { shownOnOthers: false }), track(BASS, "Bass")] });

    const onOthers = trackHeadSwitch("Synth", "On others");
    const othersHere = trackHeadSwitch("Synth", "Others here");
    expect(onOthers.getAttribute("aria-pressed")).toBe("false");
    expect(othersHere.getAttribute("aria-pressed")).toBe("true");
    expect(onOthers.title).toBe("Synth’s notes are drawn nowhere but on this track. Click to show them behind the others.");
    fireEvent.click(onOthers);
    fireEvent.click(othersHere);

    expect(onTrackSetting.mock.calls).toEqual([
      [SYNTH, { type: "shownOnOthers", on: true }],
      [SYNTH, { type: "showsOthers", on: false }],
    ]);
  });

  it("marks a track's head switches overruled while other tracks are hidden, keeping each one's own state", () => {
    renderList({ othersShown: false, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { showsOthers: false })] });

    const onOthers = trackHeadSwitch("Bass", "On others");
    const othersHere = trackHeadSwitch("Bass", "Others here");
    expect([onOthers.className, othersHere.className]).toEqual(["quiet track-switch is-overruled", "quiet track-switch is-overruled"]);
    expect([onOthers.getAttribute("aria-pressed"), othersHere.getAttribute("aria-pressed")]).toEqual(["true", "false"]);
    expect(othersHere.title).toBe("No other track’s notes are drawn behind Bass. Click to show them. (No effect while “Show other tracks” is off.)");
  });

  it("has no Rename button", () => {
    renderList();

    expect(screen.queryByRole("button", { name: /^Rename/ })).toBeNull();
  });

});

describe("a track's row", () => {
  it("dims all of a muted track's head but M and S, so a muted track is told from across the list and its switches stay readable", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass", muted: true })] });

    expect(rowOf("Bass").classList.contains("is-muted")).toBe(true);
    expect(rowOf("Synth").classList.contains("is-muted")).toBe(false);
    const mute = inRow("Bass").getByRole("button", { name: "Bass: mute" });
    expect([lineOf(mute).classList.contains("track-head"), mute.parentElement === lineOf(mute), mute.classList.contains("track-switch")]).toEqual([true, true, true]);
    expect(declares(".track-row.is-muted .track-head > :not(.track-switch)", "opacity", "0.5")).toBe(true);
  });

  it("marks the track showing, and says what a click on each would do", () => {
    renderList();

    const synth = screen.getByRole("button", { name: "Synth" });
    const bass = screen.getByRole("button", { name: "Bass" });
    expect(synth.className).toBe("track is-shown is-selected");
    expect(synth.getAttribute("aria-current")).toBe("true");
    expect(synth.title).toBe(
      "Synth is showing in the editor. Double-click or press F2 to rename it. Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks. \u21e7-click to select every track from the last one clicked to it, \u2318-click to add it to the selection or take it out. Right-click, Control-click or press Shift-F10 for Duplicate, Delete and more.",
    );
    expect(bass.className).toBe("track");
    expect(bass.getAttribute("aria-current")).toBeNull();
    expect(bass.title).toBe(
      "Show Bass in the editor. Double-click or press F2 to rename it. Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks. \u21e7-click to select every track from the last one clicked to it, \u2318-click to add it to the selection or take it out. Right-click, Control-click or press Shift-F10 for Duplicate, Delete and more.",
    );
  });

  it("says nothing of moving the only track", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });

    const synth = screen.getByRole("button", { name: "Synth" });
    expect(synth.title).toBe("Synth is showing in the editor. Double-click or press F2 to rename it. Right-click, Control-click or press Shift-F10 for Duplicate, Delete and more.");
    expect(synth.getAttribute("aria-keyshortcuts")).toBe("F2 Shift+F10 ContextMenu");
  });

  it("marks only the tracks the open proposal changes", () => {
    renderList({ proposed: [BASS] });

    expect(inRow("Bass").getByRole("img", { name: "Bass: the open proposal changes this track" }).title).toBe(
      "The open proposal changes this track.",
    );
    expect(inRow("Synth").queryByRole("img")).toBeNull();
  });

  it("offers every sound, holding the track's own, and asks for the one chosen", async () => {
    const { onSound } = renderList({ soundMenus: true });
    const menu = inRow("Bass").getByRole("combobox", { name: "Bass: sound" }) as HTMLSelectElement;

    expect(menu.value).toBe("bass");
    expect(menu.title).toBe("What Bass plays its notes with: a built-in sound, or a plugin.");
    const builtIn = [...menu.options].filter((option) => option.parentElement === menu);
    expect(builtIn.map((option) => option.textContent)).toEqual(SOUNDS.map((sound) => sound.name));
    await userEvent.setup().selectOptions(menu, "synth");
    expect(onSound).toHaveBeenCalledWith(expect.objectContaining({ id: BASS }), { kind: "sound", sound: "synth" });
  });

  it("mutes and solos, saying what each does now", async () => {
    const { onTrackSetting } = renderList({ tracks: [track(SYNTH, "Synth", { muted: true, soloed: true }), track(BASS, "Bass")] });
    const user = userEvent.setup();

    const mute = screen.getByRole("button", { name: "Synth: mute" });
    expect(mute.getAttribute("aria-pressed")).toBe("true");
    expect(mute.title).toBe("Synth is muted. Click to hear it again.");
    expect(screen.getByRole("button", { name: "Bass: mute" }).title).toBe("Mute Bass.");
    expect(screen.getByRole("button", { name: "Synth: solo" }).title).toBe(
      "Synth is soloed: tracks that are not soloed are silent. Click to end it.",
    );
    expect(screen.getByRole("button", { name: "Bass: solo" }).title).toBe(
      "Solo Bass: hear it without the tracks that are not soloed.",
    );

    await user.click(mute);
    await user.click(screen.getByRole("button", { name: "Bass: solo" }));
    expect(onTrackSetting.mock.calls).toEqual([
      [SYNTH, { type: "muted", on: false }],
      [BASS, { type: "soloed", on: true }],
    ]);
  });

  it("has a volume fader named for the track, which sets the track's volume", () => {
    const { onTrackSetting } = renderList();
    const fader = within(screen.getByRole("group", { name: "Bass: mix" })).getByRole("slider", { name: "Bass: volume" });

    expect(fader.title).toBe("Bass\u2019s volume: all the way up is as written. Option-click to put it back there.");
    fireEvent.keyDown(fader, { key: "ArrowDown" });
    expect(onTrackSetting).toHaveBeenCalledWith(BASS, { type: "volume", volume: 0.99 });
  });

});

describe("renaming a track from its row", () => {
  it("opens the name on a double-click, putting the tools away", async () => {
    renderList();
    const user = userEvent.setup();

    await user.dblClick(screen.getByRole("button", { name: "Bass" }));
    expect(inRow("Synth").queryByRole("textbox")).toBeNull();
    const box = screen.getByRole("textbox", { name: "Track name" }) as HTMLInputElement;
    expect(box.value).toBe("Bass");
    const row = box.closest("li") as HTMLElement;
    fireEvent.contextMenu(box);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(within(row).getByRole("button", { name: "Bass: mute" })).toBeTruthy();
  });

  it("opens the name on F2 while the name has the keyboard, and keeps the keyboard in the box", async () => {
    const { onPick } = renderList();

    await renameFromKeys("Bass");

    const box = screen.getByRole("textbox", { name: "Track name" }) as HTMLInputElement;
    expect(box.value).toBe("Bass");
    expect(document.activeElement).toBe(box);
    expect(onPick).not.toHaveBeenCalled();
  });

  it("tells screen readers the name renames on F2, moves on Option and an arrow, and opens its menu on Shift-F10 or the menu key", () => {
    renderList();

    expect(screen.getByRole("button", { name: "Bass" }).getAttribute("aria-keyshortcuts")).toBe("F2 Alt+ArrowUp Alt+ArrowDown Shift+F10 ContextMenu");
  });

  it("still shows the track on Enter, without opening its name", async () => {
    const { onPick } = renderList();
    screen.getByRole("button", { name: "Bass" }).focus();

    await userEvent.setup().keyboard("{Enter}");

    expect(onPick.mock.calls).toEqual([[BASS, "only"]]);
    expect(screen.queryByRole("textbox", { name: "Track name" })).toBeNull();
  });

  it("asks for a new name, and closes once it is taken", async () => {
    const { onRename } = renderList();
    const user = userEvent.setup();

    await renameFromKeys("Bass");
    await user.clear(screen.getByRole("textbox", { name: "Track name" }));
    await user.keyboard("Low end{Enter}");

    expect(onRename.mock.calls).toEqual([[BASS, "Low end"]]);
    await waitFor(() => expect(screen.queryByRole("textbox", { name: "Track name" })).toBeNull());
  });

  it("does not ask for a name that is no different, or one given up with Escape", async () => {
    const { onRename } = renderList();
    const user = userEvent.setup();

    await renameFromKeys("Bass");
    await user.type(screen.getByRole("textbox", { name: "Track name" }), " {Enter}");
    expect(screen.queryByRole("textbox", { name: "Track name" })).toBeNull();

    await renameFromKeys("Bass");
    await user.type(screen.getByRole("textbox", { name: "Track name" }), "x{Escape}");
    expect(screen.queryByRole("textbox", { name: "Track name" })).toBeNull();
    expect(onRename).not.toHaveBeenCalled();
  });

  it("stays open, with the keyboard, when the name is refused", async () => {
    const onRename = vi.fn(async () => false);
    renderList({ onRename });
    const user = userEvent.setup();

    await renameFromKeys("Bass");
    await user.type(screen.getByRole("textbox", { name: "Track name" }), "!{Enter}");

    const box = screen.getByRole("textbox", { name: "Track name" });
    expect(document.activeElement).toBe(box);
    expect(onRename).toHaveBeenCalledWith(BASS, "Bass!");
  });

  it("does not take an Enter that settles a character being composed as the end of the name", async () => {
    const { onRename } = renderList();

    await renameFromKeys("Bass");
    const box = screen.getByRole("textbox", { name: "Track name" });
    fireEvent.keyDown(box, { key: "Enter", keyCode: 229 });
    fireEvent.keyDown(box, { key: "Enter", isComposing: true });

    expect(screen.getByRole("textbox", { name: "Track name" })).toBe(box);
    expect(onRename).not.toHaveBeenCalled();
  });

  it("finishes once when Enter is followed by the box losing the keyboard", async () => {
    let settle!: (taken: boolean) => void;
    const onRename = vi.fn(() => new Promise<boolean>((resolve) => (settle = resolve)));
    renderList({ onRename });
    const user = userEvent.setup();

    await renameFromKeys("Bass");
    const box = screen.getByRole("textbox", { name: "Track name" });
    await user.type(box, "!");
    fireEvent.keyDown(box, { key: "Enter" });
    fireEvent.blur(box);
    settle(true);

    expect(onRename).toHaveBeenCalledTimes(1);
  });
});

describe("a switch in the track list", () => {
  it("flips on Space without the key going on to the app, but not on a held Space", () => {
    const { onOthersShown } = renderList();
    const all = screen.getByRole("button", { name: "Show other tracks" });
    const heard = vi.fn();
    window.addEventListener("keydown", heard);

    fireEvent.keyDown(all, { key: " " });
    fireEvent.keyDown(all, { key: " ", repeat: true });
    fireEvent.keyDown(all, { key: "a" });

    window.removeEventListener("keydown", heard);
    expect(onOthersShown.mock.calls).toEqual([[false]]);
    expect(heard).toHaveBeenCalledTimes(2);
  });

  it("says what the switch for all tracks does now", () => {
    const { rerender } = renderList();
    expect(screen.getByRole("button", { name: "Show other tracks" }).title).toBe(
      "The other tracks’ notes are drawn as outlines behind the track you are editing. Click to hide them all.",
    );
    rerender({ othersShown: false });
    expect(screen.getByRole("button", { name: "Show other tracks" }).title).toBe(
      "No track’s notes are drawn behind another. Click to show them again.",
    );
  });
});

describe("the Song map switch", () => {
  const heldClips = () => screen.queryAllByRole("list", { name: /: clips$/ });
  const songMap = () => screen.getByRole("button", { name: "Song map" });
  const withClips = { tracks: [track(SYNTH, "Synth", { clips: [clipOverBars(11, "Verse", 1, 2, BAR)] }), track(BASS, "Bass", { sound: "bass" })] };

  it("is off in a new list", () => {
    renderList();

    expect(songMap().getAttribute("aria-pressed")).toBe("false");
  });

  it("leaves the clips out of every track head, on or off, as the song map shows them", () => {
    const { rerender } = renderList(withClips);
    expect(heldClips()).toEqual([]);

    rerender({ ...withClips, clipsShown: true });

    expect(songMap().getAttribute("aria-pressed")).toBe("true");
    expect(heldClips()).toEqual([]);
  });

  it("sits beside Show other tracks in the list's header, and asks to flip", async () => {
    const { onClipsShown } = renderList();

    expect(songMap().parentElement).toBe(screen.getByRole("button", { name: "Show other tracks" }).parentElement);
    await userEvent.setup().click(songMap());

    expect(onClipsShown.mock.calls).toEqual([[true]]);
  });

  it("is there with one track, where Show other tracks is not", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });

    expect(songMap()).toBeTruthy();
  });

  it("says what it does now", () => {
    const { rerender } = renderList();
    expect(songMap().title).toBe("Click to show the song map above the piano roll: every track\u2019s clips across the whole song, the cycle and the playhead.");
    rerender({ clipsShown: true });
    expect(songMap().title).toBe(
      "The song map above the piano roll shows every track\u2019s clips across the whole song; a click on a clip shows that track there. Click to hide it.",
    );
  });
});

describe("the Add track menu", () => {
  it("offers every sound under a prompt, and asks for the one chosen", async () => {
    const { onAdd } = renderList();
    const menu = screen.getByRole("combobox", { name: "Add track" }) as HTMLSelectElement;

    expect(menu.value).toBe("");
    expect(menu.options[0].textContent).toBe("Add track…");
    await userEvent.setup().selectOptions(menu, "drums");
    expect(onAdd).toHaveBeenCalledWith("drums");
  });
});

describe("a track that plays a plugin, with the sound menus showing", () => {
  const withAPlugin = { soundMenus: true, tracks: [track(SYNTH, "Synth", { plugin: "au:aumu:dls :appl" }), track(BASS, "Bass", { sound: "bass" })] };
  const openPlugin = (name: string) => screen.queryByRole("button", { name: `${name}: open plugin` });

  it("shows Open plugin on its row as a real button, and a track without one doesn't", () => {
    renderList(withAPlugin);

    expect(openPlugin("Synth")?.textContent).toBe("Open plugin");
    expect(openPlugin("Synth")?.classList.contains("quiet")).toBe(false);
    expect(openPlugin("Bass")).toBeNull();
    expect(screen.queryByRole("combobox", { name: "Synth: change sound" })).toBeNull();
  });

  it("asks to open the plugin's window when Open plugin is pressed", async () => {
    const { onOpenPlugin } = renderList(withAPlugin);

    await userEvent.setup().click(openPlugin("Synth")!);

    expect(onOpenPlugin).toHaveBeenCalledWith(SYNTH);
  });

  it("shows the sound the plugin is on beside Open plugin, with the whole name on hover, and nothing where it has none", () => {
    renderList({ ...withAPlugin, tracks: [track(SYNTH, "Synth", { plugin: "au:aumu:Syn2:IKML", pluginSound: "80's Sci-Fi Movie" }), track(BASS, "Bass", { plugin: "au:aumu:dls :appl" })] });

    const sound = inRow("Synth").getByText("80's Sci-Fi Movie");
    expect(sound.className).toBe("track-plugin-sound");
    expect(sound.title).toBe("Synth's plugin is on the sound 80's Sci-Fi Movie");
    expect(lineOf(sound)).toBe(lineOf(openPlugin("Synth")!));
    expect(rowOf("Bass").querySelector(".track-plugin-sound")).toBeNull();
  });
});

const DLS = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const DLS_FOUND = { scanning: false, found: [DLS], effects: [], notRunning: [] };
const optionLines = (menu: HTMLElement) => [...menu.querySelectorAll("option")].filter((option) => !option.hidden).map((option) => option.textContent);

describe("a track that plays a plugin, picked by its name", () => {
  const withAPlugin = { plugins: DLS_FOUND, tracks: [track(SYNTH, "Synth", { plugin: DLS.id }), track(BASS, "Bass", { sound: "bass" })] };
  const nameButton = () => screen.getByRole("button", { name: "Synth: open plugin DLSMusicDevice" });
  const change = () => screen.getByRole("combobox", { name: "Synth: change sound" }) as HTMLSelectElement;

  it("shows the plugin's name as a button that opens it, in the menu's place, then Change and Effects on its line, and no menu or Open plugin", async () => {
    const { onOpenPlugin } = renderList(withAPlugin);

    expect(nameButton().textContent).toBe("DLSMusicDevice");
    expect(nameButton().nextElementSibling).toBe(change());
    expect(change().nextElementSibling).toBe(screen.getByRole("combobox", { name: "Synth: add an effect" }));
    expect(change().parentElement?.className).toBe("track-menus");
    expect(screen.queryByRole("combobox", { name: "Synth: sound" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Synth: open plugin" })).toBeNull();
    await userEvent.setup().click(nameButton());
    expect(onOpenPlugin).toHaveBeenCalledWith(SYNTH);
  });

  it("offers in Change the same choices as the sound menu, Rescan and the scan's line included", () => {
    const scanning = { ...DLS_FOUND, scanning: true };
    const { rerender } = renderList({ ...withAPlugin, plugins: scanning });
    const named = optionLines(change());
    expect(change().selectedOptions[0].textContent).toBe("Change");

    rerender({ ...withAPlugin, plugins: scanning, soundMenus: true });

    expect(named).toEqual(optionLines(screen.getByRole("combobox", { name: "Synth: sound" })));
    expect(named).toContain("Rescan plugins");
    expect(named).toContain("Looking for plugins…");
  });

  it("asks for what is picked in Change", async () => {
    const { onSound } = renderList(withAPlugin);
    const user = userEvent.setup();

    await user.selectOptions(change(), "Bass");
    await user.selectOptions(change(), "Rescan plugins");

    expect(onSound.mock.calls.map(([, choice]) => choice)).toEqual([
      { kind: "sound", sound: "bass" },
      { kind: "rescan" },
    ]);
    expect(change().selectedOptions[0].textContent).toBe("Change");
  });

  it("asks for nothing when Change picks the plugin the track already plays", async () => {
    const { onSound } = renderList(withAPlugin);

    await userEvent.setup().selectOptions(change(), "DLSMusicDevice (Apple)");

    expect(onSound).not.toHaveBeenCalled();
  });

  it("shows a missing plugin by its name as missing, with no button to open it, and Change beside it", () => {
    renderList({ ...withAPlugin, plugins: { ...DLS_FOUND, notRunning: [{ of: { strip: "track", track: SYNTH }, state: "missing" }] } });

    const missing = screen.getByRole("status", { name: "Synth: plugin DLSMusicDevice missing" });
    expect(missing.textContent).toBe("DLSMusicDevice (missing)");
    expect(screen.queryByRole("button", { name: /^Synth: open plugin/ })).toBeNull();
    expect(change().parentElement).toBe(missing.parentElement);
    expect(optionLines(change())).toContain("DLSMusicDevice (Apple) (missing)");
  });

  it("puts the sound the plugin is on after its name, with the whole text on hover and to screen readers", async () => {
    const { onOpenPlugin } = renderList({ ...withAPlugin, tracks: [track(SYNTH, "Synth", { plugin: DLS.id, pluginSound: "80's Sci-Fi Movie" })] });

    const named = screen.getByRole("button", { name: "Synth: open plugin DLSMusicDevice, on the sound 80's Sci-Fi Movie" });
    expect(named.textContent).toBe("DLSMusicDevice · 80's Sci-Fi Movie");
    expect(named.title.startsWith("DLSMusicDevice · 80's Sci-Fi Movie. ")).toBe(true);
    await userEvent.setup().click(named);
    expect(onOpenPlugin).toHaveBeenCalledWith(SYNTH);
  });

  it("names the sound of a missing plugin too, from what the track keeps", () => {
    renderList({ ...withAPlugin, plugins: { ...DLS_FOUND, notRunning: [{ of: { strip: "track", track: SYNTH }, state: "missing" }] }, tracks: [track(SYNTH, "Synth", { plugin: DLS.id, pluginSound: "Warm Pad" })] });

    const missing = screen.getByRole("status", { name: "Synth: plugin DLSMusicDevice, on the sound Warm Pad missing" });
    expect(missing.textContent).toBe("DLSMusicDevice · Warm Pad (missing)");
    expect(missing.title.startsWith("DLSMusicDevice · Warm Pad (missing). The plugin Synth plays through")).toBe(true);
  });

  it("names a plugin the scan didn't find by what the track keeps", () => {
    renderList({ tracks: [track(SYNTH, "Synth", { plugin: "au:aumu:choi:none" })] });

    expect(screen.getByRole("button", { name: "Synth: open plugin au:aumu:choi:none" }).textContent).toBe("au:aumu:choi:none");
  });

  it("shows a built-in sound's name as a button that opens its settings, with Change beside it, as a plugin's", async () => {
    const { onOpenSound } = renderList(withAPlugin);

    const bass = screen.getByRole("button", { name: "Bass: edit sound Bass" });
    expect(bass.textContent).toBe("Bass");
    expect(bass.nextElementSibling).toBe(screen.getByRole("combobox", { name: "Bass: change sound" }));
    expect(bass.nextElementSibling?.nextElementSibling).toBe(screen.getByRole("combobox", { name: "Bass: add an effect" }));
    expect(screen.queryByRole("combobox", { name: "Bass: sound" })).toBeNull();
    await userEvent.setup().click(bass);
    expect(onOpenSound).toHaveBeenCalledWith(BASS);
  });

  it("leaves a drum kit, which has no settings to open, one menu with its sound's name", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Drums", { sound: "drums" })] });

    expect((screen.getByRole("combobox", { name: "Drums: sound" }) as HTMLSelectElement).selectedOptions[0].textContent).toBe("Drums");
    expect(screen.queryByRole("combobox", { name: "Drums: change sound" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Drums: edit sound/ })).toBeNull();
  });

  it("puts Edit sound under a built-in sound's menu in the Sound menus way, in Open plugin's place", async () => {
    const { onOpenSound } = renderList({ ...withAPlugin, soundMenus: true });

    const edit = screen.getByRole("button", { name: "Bass: edit sound" });
    expect(edit.textContent).toBe("Edit sound");
    expect(edit.parentElement?.previousElementSibling).toBe(lineOf(screen.getByRole("combobox", { name: "Bass: sound" })));
    await userEvent.setup().click(edit);
    expect(onOpenSound).toHaveBeenCalledWith(BASS);
  });
});

describe("the Sound menus switch", () => {
  const soundMenus = () => screen.getByRole("button", { name: "Sound menus" });

  it("is off in a new list, and sits in the header beside Song map", () => {
    renderList();

    expect(soundMenus().getAttribute("aria-pressed")).toBe("false");
    expect(soundMenus().parentElement).toBe(screen.getByRole("button", { name: "Song map" }).parentElement);
  });

  it("asks to flip, and is there with one track", async () => {
    const { onSoundMenus } = renderList({ tracks: [track(SYNTH, "Synth")] });

    await userEvent.setup().click(soundMenus());

    expect(onSoundMenus.mock.calls).toEqual([[true]]);
  });

  it("switches every plugin track between its name button and its menu", () => {
    const tracks = [track(SYNTH, "Synth", { plugin: DLS.id }), track(BASS, "Bass", { plugin: DLS.id })];
    const { rerender } = renderList({ tracks, plugins: DLS_FOUND });
    expect(screen.getAllByRole("combobox", { name: /: change sound$/ })).toHaveLength(2);
    expect(screen.queryAllByRole("button", { name: /: open plugin$/ })).toEqual([]);

    rerender({ tracks, plugins: DLS_FOUND, soundMenus: true });

    expect(screen.queryAllByRole("combobox", { name: /: change sound$/ })).toEqual([]);
    expect(screen.getAllByRole("button", { name: /: open plugin$/ })).toHaveLength(2);
    expect(screen.getAllByRole("combobox", { name: /: sound$/ })).toHaveLength(2);
  });

  it("says what it does now", () => {
    const { rerender } = renderList();
    expect(soundMenus().title).toBe(
      "Each plugin track shows its plugin\u2019s name, which opens it, and Change, which picks another sound. Click to pick sounds from menus instead.",
    );
    rerender({ soundMenus: true });
    expect(soundMenus().title).toBe("Each track picks its sound from a menu, with Open plugin under it. Click to show plugins by name instead.");
  });
});

describe("each track's level meter", () => {
  const meterOf = (name: string) => inRow(name).getByRole("meter", { name: `${name}: level` });
  const fillOf = (meter: HTMLElement) => meter.querySelector(".level-meter-fill") as HTMLElement | null;

  it("fills a playing track's meter to its level and leaves a silent track's meter empty", () => {
    renderList({ levels: [{ track: SYNTH, level: 0.5, clipped: false }] });

    const playing = meterOf("Synth");
    expect(playing.getAttribute("aria-valuetext")).toBe("-6 dB");
    expect(parseFloat(fillOf(playing)?.style.width ?? "")).toBeCloseTo(90, 0);
    expect(meterOf("Bass").getAttribute("aria-valuetext")).toBe("silent");
    expect(fillOf(meterOf("Bass"))).toBeNull();
  });

  it("moves as new levels come", () => {
    const { rerender } = renderList({ levels: [{ track: SYNTH, level: 0.5, clipped: false }] });

    rerender({ levels: [{ track: BASS, level: 0.1, clipped: false }] });

    expect(fillOf(meterOf("Synth"))).toBeNull();
    expect(meterOf("Bass").getAttribute("aria-valuetext")).toBe("-20 dB");
  });

  it("marks a track that clipped", () => {
    renderList({ levels: [{ track: BASS, level: 1, clipped: true }] });

    expect(meterOf("Bass").classList.contains("is-clipped")).toBe(true);
    expect(meterOf("Bass").getAttribute("aria-valuetext")).toBe("clipping");
    expect(meterOf("Synth").classList.contains("is-clipped")).toBe(false);
  });

  it("sits under the Vol slider, in the track's mix", () => {
    renderList();

    const volume = inRow("Synth").getByRole("slider", { name: "Synth: volume" });
    const meter = meterOf("Synth");
    expect(volume.closest(".track-volume")).not.toBeNull();
    expect(meter.closest(".track-volume")).toBe(volume.closest(".track-volume"));
    expect(comesBefore(volume, meter)).toBe(true);
    expect(meter.closest(".track-mix")).not.toBeNull();
  });
});

describe("folding a track", () => {
  const arrowOf = (name: string) => screen.getByRole("button", { name: `${name}: all controls` });

  it("puts an arrow in a column of its own before the name, that says the track is open, and what a click does", () => {
    renderList();

    const arrow = arrowOf("Bass");
    expect(comesBefore(arrow, screen.getByRole("button", { name: "Bass" }))).toBe(true);
    expect(arrow.parentElement).toBe(rowOf("Bass"));
    expect(arrow.getAttribute("aria-expanded")).toBe("true");
    expect(arrow.title).toBe("Fold Bass down to its name, M, S and volume.");
  });

  it("says a folded track is folded, and what a click does", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })] });

    expect(arrowOf("Bass").getAttribute("aria-expanded")).toBe("false");
    expect(arrowOf("Bass").title).toBe("Open Bass to show all its controls.");
    expect(arrowOf("Synth").getAttribute("aria-expanded")).toBe("true");
  });

  it("folds and opens on a click", async () => {
    const { onTrackSetting } = renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })] });
    const user = userEvent.setup();

    await user.click(arrowOf("Synth"));
    await user.click(arrowOf("Bass"));

    expect(onTrackSetting.mock.calls).toEqual([
      [SYNTH, { type: "folded", on: true }],
      [BASS, { type: "folded", on: false }],
    ]);
  });

  it("is reached with Tab and folds on Enter and on Space, without Space going on to the app", async () => {
    const { onTrackSetting } = renderList();
    const user = userEvent.setup();
    const heard = vi.fn();

    screen.getByRole("button", { name: "Sound menus" }).focus();
    await user.tab();
    expect(document.activeElement).toBe(arrowOf("Synth"));
    await user.keyboard("{Enter}");
    window.addEventListener("keydown", heard);
    fireEvent.keyDown(arrowOf("Synth"), { key: " " });
    window.removeEventListener("keydown", heard);

    expect(onTrackSetting.mock.calls).toEqual([
      [SYNTH, { type: "folded", on: true }],
      [SYNTH, { type: "folded", on: true }],
    ]);
    expect(heard).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(arrowOf("Synth"));
  });

  it("shows nothing of a folded track but its arrow, its name, its volume, M, S and Keep AI Out", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })], clipsShown: true, proposed: [BASS] });
    const row = inRow("Bass");

    expect(row.getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent)).toEqual([
      "Bass: all controls",
      "Bass",
      "Bass: mute",
      "Bass: solo",
      "Bass: keep AI out",
    ]);
    expect(row.getAllByRole("slider").map((slider) => slider.getAttribute("aria-label"))).toEqual(["Bass: volume"]);
    expect(row.queryByRole("combobox")).toBeNull();
    expect(row.queryByRole("list", { name: "Bass: clips" })).toBeNull();
    expect(row.getByRole("img", { name: "Bass: the open proposal changes this track" })).toBeTruthy();
    expect(queryTrackHeadSwitch("Bass", "On others")).toBeNull();
    expect(queryTrackHeadSwitch("Bass", "Others here")).toBeNull();
    expect(rowOf("Bass").className).toBe("track-row is-folded");
    expect(rowOf("Synth").className).toBe("track-row");
  });

  it("still mutes, solos and sets the volume of a folded track", async () => {
    const { onTrackSetting } = renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })] });
    const user = userEvent.setup();

    await user.click(screen.getByRole("button", { name: "Bass: mute" }));
    await user.click(screen.getByRole("button", { name: "Bass: solo" }));
    fireEvent.keyDown(screen.getByRole("slider", { name: "Bass: volume" }), { key: "ArrowDown" });

    expect(onTrackSetting.mock.calls).toEqual([
      [BASS, { type: "muted", on: true }],
      [BASS, { type: "soloed", on: true }],
      [BASS, { type: "volume", volume: 0.99 }],
    ]);
  });

  it("selects a track by a plain click, a range by \u21e7-click, and adds or takes one out by \u2318-click", async () => {
    const { onPick } = renderList();
    const user = userEvent.setup();

    await user.click(screen.getByRole("button", { name: "Bass" }));
    await user.keyboard("{Shift>}");
    await user.click(screen.getByRole("button", { name: "Bass" }));
    await user.keyboard("{/Shift}{Meta>}");
    await user.click(screen.getByRole("button", { name: "Synth" }));
    await user.keyboard("{/Meta}");

    expect(onPick.mock.calls).toEqual([
      [BASS, "only"],
      [BASS, "range"],
      [SYNTH, "toggle"],
    ]);
  });

  it("marks every selected head, the one showing besides", () => {
    renderList({ shown: SYNTH, selected: [SYNTH, BASS] });

    const [synth, bass] = ["Synth", "Bass"].map((name) => screen.getByRole("button", { name }));
    expect([synth.classList.contains("is-selected"), bass.classList.contains("is-selected")]).toEqual([true, true]);
    expect([synth.getAttribute("aria-current"), bass.getAttribute("aria-current")]).toEqual(["true", null]);
    expect(bass.title.startsWith("Bass is selected.")).toBe(true);
  });

  it("still shows and renames a folded track from its name", async () => {
    const { onPick } = renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })] });

    await userEvent.setup().click(screen.getByRole("button", { name: "Bass" }));
    await renameFromKeys("Bass");

    expect(onPick).toHaveBeenCalledWith(BASS, "only");
    expect(screen.getByRole("textbox", { name: "Track name" })).toBeTruthy();
  });
});

describe("a track's menu", () => {
  const menuOf = (name: string) => screen.queryByRole("menu", { name });

  it("opens on a right-click anywhere on the head, named for the track, with its first item ready for the keys", () => {
    renderList();

    fireEvent.contextMenu(inRow("Bass").getByRole("button", { name: "Bass: mute" }));

    const menu = menuOf("Bass") as HTMLElement;
    expect(Array.from(menu.querySelectorAll("[role^=menuitem]")).map((item) => item.getAttribute("aria-label") ?? item.textContent)).toEqual([
      "Duplicate",
      "Delete",
      "Export Track as MIDI…",
      "Bounce to Audio",
      "Show this track’s notes on other tracks",
      "Show other tracks’ notes here",
      "Keep AI Out",
      ...TRACK_COLOURS.map(colourWords),
    ]);
    expect(document.activeElement).toBe(within(menu).getByRole("menuitem", { name: "Duplicate" }));
  });

  it("bounces an instrument track or an audio track to audio, saying what it does and how to undo it, and closes", () => {
    const { onBounce } = renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Vox", { sound: AUDIO })] });

    const bounce = trackMenuItem("Synth", "Bounce to Audio");
    expect(bounce.title).toBe("Bounce Synth to audio: a new audio track under it plays what it plays, through its effects, and Synth is muted. ⌘Z takes it back.");
    fireEvent.click(bounce);
    expect(menuOf("Synth")).toBeNull();
    fireEvent.click(trackMenuItem("Vox", "Bounce to Audio"));

    expect(onBounce.mock.calls).toEqual([[SYNTH], [BASS]]);
  });

  it("duplicates and deletes, saying how to undo it, and closes", () => {
    const { onDuplicate, onDelete } = renderList();

    const copy = trackMenuItem("Bass", "Duplicate");
    expect(copy.title).toBe("Duplicate Bass: a copy with the same notes, straight after it. ⌘Z takes it away.");
    fireEvent.click(copy);
    expect(menuOf("Bass")).toBeNull();
    const remove = trackMenuItem("Bass", "Delete");
    expect(remove.title).toBe("Delete Bass and its notes. ⌘Z brings it back.");
    fireEvent.click(remove);

    expect(onDuplicate.mock.calls).toEqual([[BASS]]);
    expect(onDelete.mock.calls).toEqual([[BASS]]);
  });

  it("exports a track alone, named for the singer its plugin is, and closes", () => {
    const singers = {
      ...DLS_FOUND,
      found: [
        { id: "au:aumu:fake:svst", name: SYNTHESIZER_V_PLUGIN, maker: "Test" },
        { id: "au:aumu:fake:voca", name: VOCALOID_PLUGIN, maker: "Test" },
      ],
    };
    const { onExport } = renderList({
      plugins: singers,
      tracks: [track(SYNTH, "Lead", { plugin: "au:aumu:fake:svst" }), track(BASS, "Choir", { plugin: "au:aumu:fake:voca" }), track(3, "Keys")],
    });

    const sung = trackMenuItem("Lead", "Export for Synthesizer V…");
    expect(sung.title).toBe("Write Lead alone as a MIDI file, with its notes, its words, the tempo and the time signature, where you choose.");
    fireEvent.click(sung);
    expect(menuOf("Lead")).toBeNull();
    chooseFromTrackMenu("Choir", "Export for Vocaloid…");
    chooseFromTrackMenu("Keys", "Export Track as MIDI…");

    expect(onExport.mock.calls).toEqual([[SYNTH], [BASS], [3]]);
  });

  it("offers no export for an audio track, which holds no notes", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Vocals", { sound: "audio" })] });

    expect(queryTrackMenuItem("Vocals", "Export Track as MIDI…")).toBeNull();
    expect(trackMenuItem("Synth", "Export Track as MIDI…")).toBeTruthy();
  });

  it("ticks a track's two switches for other tracks' notes, and flips them", () => {
    const { onTrackSetting } = renderList({ tracks: [track(SYNTH, "Synth", { shownOnOthers: false }), track(BASS, "Bass")] });

    const onOthers = trackMenuItem("Synth", "On others");
    const othersHere = trackMenuItem("Synth", "Others here");
    expect(onOthers.getAttribute("aria-checked")).toBe("false");
    expect(othersHere.getAttribute("aria-checked")).toBe("true");
    expect(onOthers.title).toBe("Synth’s notes are drawn nowhere but on this track. Choose to show them behind the others.");
    expect(othersHere.title).toBe("The other tracks’ notes are drawn behind Synth. Choose to edit it on its own.");
    fireEvent.click(onOthers);
    chooseFromTrackMenu("Synth", "Others here");

    expect(onTrackSetting.mock.calls).toEqual([
      [SYNTH, { type: "shownOnOthers", on: true }],
      [SYNTH, { type: "showsOthers", on: false }],
    ]);
  });

  it("says in the menu that a track's switches have no effect while other tracks are hidden", () => {
    renderList({ othersShown: false, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { showsOthers: false })] });

    const overruled = trackMenuItem("Bass", "Others here");
    expect(overruled.textContent).toContain("No effect while “Show other tracks” is off.");
    expect(overruled.title).toBe("No other track’s notes are drawn behind Bass. Choose to show them. (No effect while “Show other tracks” is off.)");
  });

  it("offers no switches and no delete for the only track, and says why", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });

    expect(screen.queryByRole("button", { name: "Show other tracks" })).toBeNull();
    expect(queryTrackMenuItem("Synth", "On others")).toBeNull();
    const remove = trackMenuItem("Synth", "Delete");
    expect(remove.disabled).toBe(true);
    expect(remove.title).toBe("A project keeps at least one track, so this one cannot be deleted.");
  });

  it("still offers the switches when the track heads are set to leave them off the head", () => {
    renderList({ trackHeads: { ...TRACK_HEADS_ALL_SHOWN, notesBehind: false } });

    expect(queryTrackHeadSwitch("Bass", "On others")).toBeNull();
    expect(queryTrackHeadSwitch("Bass", "Others here")).toBeNull();
    expect(trackMenuItem("Bass", "On others")).toBeTruthy();
    expect(trackMenuItem("Bass", "Others here")).toBeTruthy();
  });

  it.each([
    ["Shift-F10", { key: "F10", shiftKey: true }],
    ["the menu key", { key: "ContextMenu" }],
  ])("opens from the keys on %s, and Escape closes it and gives the keyboard back to where it was", async (_, press) => {
    renderList();
    const mute = inRow("Bass").getByRole("button", { name: "Bass: mute" });

    mute.focus();
    fireEvent.keyDown(mute, press);
    expect(document.activeElement).toBe(within(menuOf("Bass") as HTMLElement).getByRole("menuitem", { name: "Duplicate" }));
    await userEvent.setup().keyboard("{Escape}");

    expect(menuOf("Bass")).toBeNull();
    expect(document.activeElement).toBe(mute);
  });

  it("moves between its items on the arrow keys, skipping one that cannot be chosen, and keeps the keys from the app", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });
    const heard = vi.fn();
    window.addEventListener("keydown", heard);
    const menu = openTrackMenu("Synth");

    expect(document.activeElement).toBe(within(menu).getByRole("menuitem", { name: "Duplicate" }));
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "ArrowDown" });
    expect(document.activeElement).toBe(within(menu).getByRole("menuitem", { name: "Export Track as MIDI…" }));
    window.removeEventListener("keydown", heard);
    expect(heard).not.toHaveBeenCalled();
  });

  it("closes on Tab, keeping the keys in the head rather than letting them wander off with the menu still open", () => {
    renderList();
    const menu = openTrackMenu("Bass");

    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Tab" });

    expect(menu.isConnected).toBe(false);
  });

  it("stays inside the window when opened near its edge", () => {
    renderList();
    fireEvent.contextMenu(screen.getByRole("button", { name: "Bass" }), { clientX: window.innerWidth + 500, clientY: window.innerHeight + 500 });

    const menu = menuOf("Bass") as HTMLElement;
    expect(parseFloat(menu.style.left)).toBeLessThanOrEqual(window.innerWidth);
    expect(parseFloat(menu.style.top)).toBeLessThanOrEqual(window.innerHeight);
  });

  it("gives the keys back to the app when it was opened by the pointer and is closed", async () => {
    renderList();
    openTrackMenu("Bass");

    await userEvent.setup().keyboard("{Escape}");

    expect(menuOf("Bass")).toBeNull();
    expect(document.activeElement).toBe(document.body);
  });

  it("does not open while the track's name is being typed", async () => {
    renderList();
    await renameFromKeys("Bass");

    fireEvent.keyDown(screen.getByRole("textbox", { name: "Track name" }), { key: "F10", shiftKey: true });

    expect(menuOf("Bass")).toBeNull();
  });

  it("does not start moving the track on a Control-click, which opens the menu", () => {
    const { onMove } = renderList();
    const head = rowOf("Bass").querySelector(".track-head") as HTMLElement;

    fireEvent.mouseDown(head, { button: 0, ctrlKey: true, clientX: 10, clientY: 10 });
    fireEvent.mouseMove(window, { clientX: 10, clientY: -200 });
    fireEvent.mouseUp(window, { clientX: 10, clientY: -200 });

    expect(onMove).not.toHaveBeenCalled();
  });
});

describe("what stays in view while the tracks scroll", () => {
  const scrolled = () => screen.getByRole("group", { name: "Track rows" });

  it("scrolls the track rows in a box of their own", () => {
    renderList();

    expect(scrolled().contains(rowOf("Synth"))).toBe(true);
    expect(scrolled().contains(rowOf("Bass"))).toBe(true);
  });

  it("keeps Add track and Master out of the scrolling box, Add track first", () => {
    renderList();
    const add = screen.getByRole("combobox", { name: "Add track" });
    const master = screen.getByRole("group", { name: "Master" });

    expect(scrolled().contains(add)).toBe(false);
    expect(scrolled().contains(master)).toBe(false);
    expect(comesBefore(scrolled(), add)).toBe(true);
    expect(comesBefore(add, master)).toBe(true);
  });
});
