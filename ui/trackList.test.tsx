import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { overviewBlock as blockIn, overviewOf } from "./testing/clipsOverview";
import { clipOverBars, emptyProject, MASTER_AT_REST, REST_VOLUME, REVERB_AT_REST, SOUNDS, track } from "./testing/fakeBridge";
import { AUDIO } from "./bridge";
import { TrackList, type TrackListProps } from "./TrackList";
import { TRACK_HEADS_ALL_SHOWN } from "./trackHeads";

afterEach(cleanup);

const SYNTH = 1;
const BASS = 2;
const BAR = emptyProject.ticksPerBar;
const BASSLINE = 21;

function renderList(props: Partial<TrackListProps> = {}) {
  const calls = {
    onShow: vi.fn(),
    onAdd: vi.fn(),
    onRename: vi.fn(async () => true),
    onDuplicate: vi.fn(),
    onMove: vi.fn(async () => {}),
    onSound: vi.fn(),
    onGlide: vi.fn(),
    onOpenPlugin: vi.fn(),
    onOpenSound: vi.fn(),
    effectActions: { onEffect: vi.fn(), onOpenEffect: vi.fn(), onRemoveEffect: vi.fn() },
    onDelete: vi.fn(),
    onTrackSetting: vi.fn(async () => {}),
    onOthersShown: vi.fn(),
    onClipsShown: vi.fn(),
    onSoundMenus: vi.fn(),
    onShowClip: vi.fn(),
  };
  const all: TrackListProps = {
    tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass" })],
    shown: SYNTH,
    othersShown: true,
    clipsShown: false,
    soundMenus: false,
    trackHeads: TRACK_HEADS_ALL_SHOWN,
    restVolume: REST_VOLUME,
    playheadTick: 0,
    levels: [],
    proposed: [],
    sounds: SOUNDS,
    plugins: { scanning: false, found: [], effects: [], missing: [], missingEffects: [] },
    lengthTicks: emptyProject.lengthTicks,
    ticksPerBar: BAR,
    selectedClip: null,
    master: { volume: MASTER_AT_REST, onVolume: async () => {}, onDragStart: () => {}, onDragEnd: () => {} },
    reverb: { size: REVERB_AT_REST, mix: REVERB_AT_REST, onReverb: async () => {}, onDragStart: () => {}, onDragEnd: () => {} },
    sliders: { onPan: async () => {}, onSend: async () => {}, onDragStart: () => {}, onDragEnd: () => {} },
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
  it("heads the track with its fold arrow, its name, M and S on the first line", () => {
    renderList({ proposed: [BASS], clipsShown: true });

    const head = rowOf("Bass").firstElementChild as HTMLElement;
    expect(head.className).toBe("track-head");
    expect(within(head).getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent)).toEqual([
      "Bass: all controls",
      "Bass",
      "Bass: mute",
      "Bass: solo",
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

  it("gives Vol a line of its own, and puts the Pan and Send knobs, the two switches and the tools on the line under it", () => {
    renderList();
    const mix = screen.getByRole("group", { name: "Bass: mix" });
    const toolsLine = within(mix.nextElementSibling as HTMLElement);

    expect(within(mix).getAllByRole("slider").map((slider) => slider.getAttribute("aria-label"))).toEqual(["Bass: volume"]);
    const pan = toolsLine.getByRole("slider", { name: "Bass: pan" });
    const send = toolsLine.getByRole("slider", { name: "Bass: reverb send" });
    const onOthers = toolsLine.getByRole("button", { name: "Bass: on others" });
    const duplicate = toolsLine.getByRole("button", { name: "Duplicate Bass" });
    expect(comesBefore(pan, send) && comesBefore(send, onOthers) && comesBefore(onOthers, duplicate)).toBe(true);
  });

  it("has no Rename button", () => {
    renderList();

    expect(screen.queryByRole("button", { name: /^Rename/ })).toBeNull();
  });

  it("deletes with a trash can drawn for the pointer and named for screen readers", () => {
    renderList();

    const remove = inRow("Bass").getByRole("button", { name: "Delete Bass" });
    const icon = remove.querySelector("svg");
    expect(icon?.getAttribute("aria-hidden")).toBe("true");
    expect(remove.textContent).toBe("");
  });
});

describe("a track's row", () => {
  it("marks the track showing, and says what a click on each would do", () => {
    renderList();

    const synth = screen.getByRole("button", { name: "Synth" });
    const bass = screen.getByRole("button", { name: "Bass" });
    expect(synth.className).toBe("track is-shown");
    expect(synth.getAttribute("aria-current")).toBe("true");
    expect(synth.title).toBe(
      "Synth is showing in the editor. Double-click or press F2 to rename it. Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks.",
    );
    expect(bass.className).toBe("track");
    expect(bass.getAttribute("aria-current")).toBeNull();
    expect(bass.title).toBe(
      "Show Bass in the editor. Double-click or press F2 to rename it. Drag it, or press \u2325\u2191 or \u2325\u2193, to move it up or down the tracks.",
    );
  });

  it("says nothing of moving the only track", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });

    const synth = screen.getByRole("button", { name: "Synth" });
    expect(synth.title).toBe("Synth is showing in the editor. Double-click or press F2 to rename it.");
    expect(synth.getAttribute("aria-keyshortcuts")).toBe("F2");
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

  it("flips a track's two switches for other tracks' notes, overruled while all are hidden", async () => {
    const { onTrackSetting, rerender } = renderList({ tracks: [track(SYNTH, "Synth", { shownOnOthers: false }), track(BASS, "Bass")] });
    const user = userEvent.setup();

    const onOthers = screen.getByRole("button", { name: "Synth: on others" });
    const othersHere = screen.getByRole("button", { name: "Synth: others here" });
    expect(onOthers.title).toBe("Synth’s notes are drawn nowhere but on this track. Click to show them behind the others.");
    expect(othersHere.title).toBe("The other tracks’ notes are drawn behind Synth. Click to edit it on its own.");
    expect(screen.getByRole("button", { name: "Bass: on others" }).title).toBe(
      "Bass’s notes are drawn behind the other tracks. Click to keep them to this track.",
    );
    await user.click(onOthers);
    await user.click(othersHere);
    expect(onTrackSetting.mock.calls).toEqual([
      [SYNTH, { type: "shownOnOthers", on: true }],
      [SYNTH, { type: "showsOthers", on: false }],
    ]);

    rerender({ othersShown: false, tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { showsOthers: false })] });
    const overruled = screen.getByRole("button", { name: "Bass: others here" });
    expect(overruled.className).toBe("quiet track-switch track-icon-switch is-overruled");
    expect(overruled.title).toBe(
      "No other track’s notes are drawn behind Bass. Click to show them. (No effect while “Show other tracks” is off.)",
    );
  });

  it("has no switches for other tracks' notes, and no delete, when it is the only track", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });

    expect(screen.queryByRole("button", { name: "Show other tracks" })).toBeNull();
    expect(screen.queryByRole("group", { name: "Synth: other tracks’ notes" })).toBeNull();
    const remove = screen.getByRole("button", { name: "Delete Synth" }) as HTMLButtonElement;
    expect(remove.disabled).toBe(true);
    expect(remove.title).toBe("A project keeps at least one track, so this one cannot be deleted.");
  });

  it("duplicates and deletes on a click, saying how to undo it", async () => {
    const { onDuplicate, onDelete } = renderList();
    const user = userEvent.setup();

    const copy = screen.getByRole("button", { name: "Duplicate Bass" });
    const remove = screen.getByRole("button", { name: "Delete Bass" });
    expect(copy.title).toBe("Duplicate Bass: a copy with the same notes, straight after it. ⌘Z takes it away.");
    expect(remove.title).toBe("Delete Bass and its notes. ⌘Z brings it back.");
    await user.click(copy);
    await user.click(remove);
    expect(onDuplicate.mock.calls).toEqual([[BASS]]);
    expect(onDelete.mock.calls).toEqual([[BASS]]);
  });

  it("ends with Duplicate and Delete as track tools, Delete set apart", () => {
    renderList();

    const tools = Array.from(rowOf("Bass").querySelectorAll(".track-tool"));
    expect(tools.map((tool) => tool.getAttribute("aria-label"))).toEqual(["Duplicate Bass", "Delete Bass"]);
    expect(tools.map((tool) => tool.classList.contains("track-tool-apart"))).toEqual([false, true]);
  });

  it("ignores the second click of a double-click on Duplicate and on Delete", () => {
    const { onDuplicate, onDelete } = renderList();

    fireEvent.click(screen.getByRole("button", { name: "Duplicate Bass" }), { detail: 2 });
    fireEvent.click(screen.getByRole("button", { name: "Delete Bass" }), { detail: 2 });

    expect(onDuplicate).not.toHaveBeenCalled();
    expect(onDelete).not.toHaveBeenCalled();
  });

  it("keeps the keyboard on a button clicked from the keyboard, and gives it back after a pointer click", () => {
    const { onDuplicate } = renderList();
    const copy = screen.getByRole("button", { name: "Duplicate Bass" });

    copy.focus();
    fireEvent.click(copy, { detail: 0 });
    expect(document.activeElement).toBe(copy);
    fireEvent.click(copy, { detail: 1 });
    expect(document.activeElement).not.toBe(copy);
    expect(onDuplicate.mock.calls).toEqual([[BASS], [BASS]]);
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
    expect(within(row).queryByRole("button", { name: "Duplicate Bass" })).toBeNull();
    expect(within(row).queryByRole("button", { name: "Delete Bass" })).toBeNull();
    expect(within(row).getByRole("button", { name: "Bass: mute" })).toBeTruthy();
  });

  it("opens the name on F2 while the name has the keyboard, and keeps the keyboard in the box", async () => {
    const { onShow } = renderList();

    await renameFromKeys("Bass");

    const box = screen.getByRole("textbox", { name: "Track name" }) as HTMLInputElement;
    expect(box.value).toBe("Bass");
    expect(document.activeElement).toBe(box);
    expect(onShow).not.toHaveBeenCalled();
  });

  it("tells screen readers the name renames on F2 and moves on Option and an arrow", () => {
    renderList();

    expect(screen.getByRole("button", { name: "Bass" }).getAttribute("aria-keyshortcuts")).toBe("F2 Alt+ArrowUp Alt+ArrowDown");
  });

  it("still shows the track on Enter, without opening its name", async () => {
    const { onShow } = renderList();
    screen.getByRole("button", { name: "Bass" }).focus();

    await userEvent.setup().keyboard("{Enter}");

    expect(onShow.mock.calls).toEqual([[BASS]]);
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

describe("a track's clips overview", () => {
  const VERSE = 11;
  const CHORUS = 12;
  const eightBars = { lengthTicks: 8 * BAR };
  const withClips = {
    ...eightBars,
    clipsShown: true,
    tracks: [
      track(SYNTH, "Synth", { clips: [clipOverBars(VERSE, "Verse", 1, 2, BAR), clipOverBars(CHORUS, "Chorus", 5, 4, BAR)] }),
      track(BASS, "Bass", { sound: "bass", clips: [clipOverBars(BASSLINE, "Bassline", 3, 2, BAR)] }),
    ],
  };
  const placeOf = (block: HTMLElement) => ({ left: block.parentElement?.style.left, width: block.parentElement?.style.width });

  it("shows each row's clips at their share of the whole project", () => {
    renderList(withClips);

    expect(overviewOf("Synth").getAllByRole("button").map((block) => block.getAttribute("aria-label"))).toEqual([
      "Verse, bars 1 to 2",
      "Chorus, bars 5 to 8",
    ]);
    expect(placeOf(blockIn("Synth", "Verse"))).toEqual({ left: "0%", width: "25%" });
    expect(placeOf(blockIn("Synth", "Chorus"))).toEqual({ left: "50%", width: "50%" });
    expect(placeOf(blockIn("Bass", "Bassline"))).toEqual({ left: "25%", width: "25%" });
  });

  it("asks to show a clip's track with that clip selected when its block is clicked", async () => {
    const { onShowClip } = renderList(withClips);

    await userEvent.setup().click(blockIn("Bass", "Bassline"));

    expect(onShowClip).toHaveBeenCalledWith(BASS, BASSLINE);
    expect(blockIn("Bass", "Bassline").title).toBe("Show Bass in the editor with this clip selected.");
  });

  it("marks the clip selected in the editor", () => {
    renderList({ ...withClips, selectedClip: CHORUS });

    expect(blockIn("Synth", "Chorus").getAttribute("aria-current")).toBe("true");
    expect(blockIn("Synth", "Verse").getAttribute("aria-current")).toBeNull();
    expect(blockIn("Bass", "Bassline").getAttribute("aria-current")).toBeNull();
  });
});

describe("the Show clips switch", () => {
  const strips = () => screen.queryAllByRole("list", { name: /: clips$/ });

  it("hides every track's clips strip while it is off", () => {
    renderList();

    expect(screen.getByRole("button", { name: "Show clips" }).getAttribute("aria-pressed")).toBe("false");
    expect(strips()).toEqual([]);
  });

  it("shows a clips strip on every track while it is on, on its own line between the menus and the mix", () => {
    renderList({ clipsShown: true });

    expect(screen.getByRole("button", { name: "Show clips" }).getAttribute("aria-pressed")).toBe("true");
    expect(strips()).toHaveLength(2);
    const strip = screen.getByRole("list", { name: "Bass: clips" });
    expect(strip.parentElement).toBe(rowOf("Bass"));
    expect(comesBefore(inRow("Bass").getByRole("combobox", { name: "Bass: add an effect" }), strip)).toBe(true);
    expect(strip.nextElementSibling).toBe(screen.getByRole("group", { name: "Bass: mix" }));
  });

  it("sits beside Show other tracks in the list's header, and asks to flip", async () => {
    const { onClipsShown } = renderList();
    const clips = screen.getByRole("button", { name: "Show clips" });

    expect(clips.parentElement).toBe(screen.getByRole("button", { name: "Show other tracks" }).parentElement);
    await userEvent.setup().click(clips);

    expect(onClipsShown.mock.calls).toEqual([[true]]);
  });

  it("is there with one track, where Show other tracks is not", () => {
    renderList({ tracks: [track(SYNTH, "Synth")] });

    expect(screen.getByRole("button", { name: "Show clips" })).toBeTruthy();
  });

  it("says what it does now", () => {
    const { rerender } = renderList();
    expect(screen.getByRole("button", { name: "Show clips" }).title).toBe("Click to show a strip under each track\u2019s menus of where its clips are.");
    rerender({ clipsShown: true });
    expect(screen.getByRole("button", { name: "Show clips" }).title).toBe(
      "Each track shows a strip of where its clips are; a click on a clip shows that track with the clip selected. Click to hide the strips.",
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
});

const DLS = { id: "au:aumu:dls :appl", name: "DLSMusicDevice", maker: "Apple" };
const DLS_FOUND = { scanning: false, found: [DLS], effects: [], missing: [], missingEffects: [] };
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
    renderList({ ...withAPlugin, plugins: { ...DLS_FOUND, missing: [SYNTH] } });

    const missing = screen.getByRole("status", { name: "Synth: plugin DLSMusicDevice missing" });
    expect(missing.textContent).toBe("DLSMusicDevice (missing)");
    expect(screen.queryByRole("button", { name: /^Synth: open plugin/ })).toBeNull();
    expect(change().parentElement).toBe(missing.parentElement);
    expect(optionLines(change())).toContain("DLSMusicDevice (Apple) (missing)");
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

  it("is off in a new list, and sits in the header beside Show clips", () => {
    renderList();

    expect(soundMenus().getAttribute("aria-pressed")).toBe("false");
    expect(soundMenus().parentElement).toBe(screen.getByRole("button", { name: "Show clips" }).parentElement);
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

  it("puts an arrow before the name that says the track is open, and what a click does", () => {
    renderList();

    const arrow = arrowOf("Bass");
    expect(comesBefore(arrow, screen.getByRole("button", { name: "Bass" }))).toBe(true);
    expect(lineOf(arrow).className).toBe("track-head");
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

  it("shows nothing of a folded track but its arrow, its name, its volume, M and S", () => {
    renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })], clipsShown: true, proposed: [BASS] });
    const row = inRow("Bass");

    expect(row.getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent)).toEqual([
      "Bass: all controls",
      "Bass",
      "Bass: mute",
      "Bass: solo",
    ]);
    expect(row.getAllByRole("slider").map((slider) => slider.getAttribute("aria-label"))).toEqual(["Bass: volume"]);
    expect(row.queryByRole("combobox")).toBeNull();
    expect(row.queryByRole("list", { name: "Bass: clips" })).toBeNull();
    expect(row.getByRole("img", { name: "Bass: the open proposal changes this track" })).toBeTruthy();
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

  it("still shows and renames a folded track from its name", async () => {
    const { onShow } = renderList({ tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { folded: true })] });

    await userEvent.setup().click(screen.getByRole("button", { name: "Bass" }));
    await renameFromKeys("Bass");

    expect(onShow).toHaveBeenCalledWith(BASS);
    expect(screen.getByRole("textbox", { name: "Track name" })).toBeTruthy();
  });
});
