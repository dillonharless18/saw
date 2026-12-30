import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { EditCommand, ProjectView, SectionView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { kindOf } from "../testing/fakeSections";
import { renderLoaded } from "../testing/renderLoaded";
import { GUTTER, pressKey, project, useFixedRollSize } from "../testing/rollFixture";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

const BAR = project.ticksPerBar;
const SONG_BARS = 16;
const LANE_WIDTH = 768;

const section = (id: number, name: string, firstBar: number, lastBar: number): SectionView => ({
  id,
  name,
  kind: kindOf(name),
  startTick: (firstBar - 1) * BAR,
  endTick: lastBar * BAR,
});

const VERSE = section(7, "Verse 1", 1, 4);
const CHORUS = section(8, "Chorus 1", 5, 8);
const song = (sections: SectionView[], changed: Partial<ProjectView> = {}): ProjectView => ({
  ...project,
  lengthBars: SONG_BARS,
  lengthTicks: SONG_BARS * BAR,
  cycleOn: false,
  cycleRange: { startTick: 0, endTick: SONG_BARS * BAR },
  sections,
  ...changed,
});

async function renderSong(start: ProjectView) {
  const bridge = createFakeBridge(start);
  bridge.appliesTheCycle = true;
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const rollLane = () => {
  const lanes = screen.getAllByRole("list", { name: "Sections" });
  return lanes[lanes.length - 1];
};
const block = (name: RegExp | string) => within(rollLane()).getByRole("button", { name });
const sectionCommands = (commands: readonly EditCommand[]) => commands.filter((command) => /Section|Cycl/u.test(command.type));

function laneMeasured(lane: HTMLElement) {
  lane.getBoundingClientRect = () => ({ left: GUTTER, width: LANE_WIDTH, top: 0, bottom: 24, right: GUTTER + LANE_WIDTH, height: 24, x: GUTTER, y: 0, toJSON: () => ({}) });
}
const xOfBar = (bar: number) => GUTTER + ((bar - 1) / SONG_BARS) * LANE_WIDTH;

describe("the sections lane in a new song", () => {
  it("is there, empty, with a + that adds a section of 8 bars at the start", async () => {
    const { bridge, user } = await renderSong(song([]));
    expect(within(rollLane()).queryAllByRole("button")).toEqual([]);

    await user.click(screen.getByRole("button", { name: "Add a section, bars 1 to 8" }));
    const menu = screen.getByRole("menu", { name: "New section, bars 1 to 8" });
    expect(within(menu).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Intro", "Verse 1", "Pre-chorus", "Chorus 1", "Bridge", "Break", "Outro", "Other name…"]);
    await user.click(within(menu).getByRole("menuitem", { name: "Verse 1" }));

    expect(bridge.commands).toEqual([{ type: "addSection", name: "Verse 1", startTick: 0, endTick: 8 * BAR }]);
    await waitFor(() => expect(block("Verse 1, bars 1 to 8")).toBeTruthy());
  });

  it("takes a name of your own from Other name…, and Esc there adds nothing", async () => {
    const { bridge, user } = await renderSong(song([VERSE]));

    await user.click(screen.getByRole("button", { name: "Add a section, bars 5 to 12" }));
    await user.click(screen.getByRole("menuitem", { name: "Other name…" }));
    await user.keyboard("Solo{Enter}");
    expect(bridge.commands).toEqual([{ type: "addSection", name: "Solo", startTick: 4 * BAR, endTick: 12 * BAR }]);

    await user.click(await screen.findByRole("button", { name: "Add a section, bars 13 to 16" }));
    await user.click(screen.getByRole("menuitem", { name: "Other name…" }));
    await user.keyboard("Tag{Escape}");
    expect(bridge.commands).toHaveLength(1);
  });

  it("offers the gap pointed at between two sections", async () => {
    const { bridge, user } = await renderSong(song([VERSE, section(9, "Outro", 11, 14)]));
    laneMeasured(rollLane());

    await act(async () => {
      fireEvent.click(rollLane(), { clientX: xOfBar(6) });
    });
    await user.click(screen.getByRole("menuitem", { name: "Chorus 1" }));

    expect(bridge.commands).toEqual([{ type: "addSection", name: "Chorus 1", startTick: 4 * BAR, endTick: 10 * BAR }]);
  });

  it("fills a gap from the keyboard: the one after the selected section, or the first once there is no room at the end", async () => {
    const { bridge, user } = await renderSong(song([section(1, "Verse 1", 1, 2), CHORUS, section(3, "Outro", 11, SONG_BARS)]));
    expect(screen.getAllByRole("button", { name: "Add a section, bars 3 to 4" }).length).toBeGreaterThan(0);

    await user.click(block(/^Chorus 1/u));

    await user.click(screen.getAllByRole("button", { name: "Add a section, bars 9 to 10" }).at(-1)!);
    await user.click(await screen.findByRole("menuitem", { name: "Bridge" }));
    expect(bridge.commands).toEqual([{ type: "addSection", name: "Bridge", startTick: 8 * BAR, endTick: 10 * BAR }]);
  });

  it("disables the + once the sections fill the song, and says why", async () => {
    await renderSong(song([section(1, "Verse 1", 1, SONG_BARS)]));
    const add = screen.getByRole("button", { name: "Add a section" }) as HTMLButtonElement;
    expect(add.disabled).toBe(true);
    expect(add.title).toMatch(/make the song longer, or shorten a section/u);
  });
});

describe("naming a section", () => {
  it("double-click, type and Enter renames it; Esc puts the old name back", async () => {
    const { bridge, user } = await renderSong(song([VERSE]));

    await user.dblClick(block(/^Verse 1/u));
    await user.clear(screen.getByRole("textbox", { name: "Section name" }));
    await user.keyboard("Verse A{Enter}");
    expect(bridge.commands).toEqual([{ type: "renameSection", sectionId: VERSE.id, name: "Verse A" }]);
    await waitFor(() => expect(block("Verse A, bars 1 to 4")).toBeTruthy());

    await user.dblClick(block(/^Verse A/u));
    await user.keyboard("Nope{Escape}");
    expect(bridge.commands).toHaveLength(1);
    await waitFor(() => expect(block("Verse A, bars 1 to 4")).toBeTruthy());
  });

  it("Enter on a section renames it from the keyboard, and gives the keys back to it", async () => {
    const { bridge, user } = await renderSong(song([VERSE]));
    block(/^Verse 1/u).focus();

    await user.keyboard("{Enter}");
    await user.clear(screen.getByRole("textbox", { name: "Section name" }));
    await user.keyboard("Hook{Enter}");

    expect(bridge.commands).toEqual([{ type: "renameSection", sectionId: VERSE.id, name: "Hook" }]);
    await waitFor(() => expect(document.activeElement).toBe(block(/^Hook/u)));
  });

  it("says why when the engine refuses a name, and keeps the box open", async () => {
    const { user } = await renderSong(song([VERSE]));

    await user.dblClick(block(/^Verse 1/u));
    await user.clear(screen.getByRole("textbox", { name: "Section name" }));
    await user.keyboard("{Enter}");

    expect(await screen.findByText(/Could not rename the section: nothing was changed: a section needs a name/u)).toBeTruthy();
    expect(screen.getByRole("textbox", { name: "Section name" })).toBeTruthy();
  });
});

describe("changing where a section lies", () => {
  it("Shift-arrows move its end a bar and stop where the next section starts; Option-Shift-arrows move its start", async () => {
    const { bridge } = await renderSong(song([VERSE, section(8, "Chorus 1", 6, 8)]));
    const verse = block(/^Verse 1/u);
    verse.focus();

    await pressKey("ArrowRight", { shiftKey: true }, verse);
    await pressKey("ArrowRight", { shiftKey: true }, block(/^Verse 1/u));
    await pressKey("ArrowLeft", { shiftKey: true, altKey: true }, block(/^Verse 1/u));
    await pressKey("ArrowRight", { shiftKey: true, altKey: true }, block(/^Verse 1/u));

    expect(sectionCommands(bridge.commands)).toEqual([
      { type: "setSectionRange", sectionId: VERSE.id, startTick: 0, endTick: 5 * BAR },
      { type: "setSectionRange", sectionId: VERSE.id, startTick: BAR, endTick: 5 * BAR },
    ]);
    await waitFor(() => expect(block("Verse 1, bars 2 to 5")).toBeTruthy());
  });

  it("dragging an end snaps it to a bar, stops at the next section and moves no note", async () => {
    const { bridge } = await renderSong(song([VERSE, section(8, "Chorus 1", 9, 12)]));
    laneMeasured(rollLane());
    const end = rollLane().querySelector(".section-edge.is-end")!;

    await act(async () => {
      fireEvent.mouseDown(end, { button: 0, clientX: xOfBar(5) });
      fireEvent.mouseMove(window, { clientX: xOfBar(12.2) });
      fireEvent.mouseUp(window, { button: 0, clientX: xOfBar(12.2) });
    });

    expect(bridge.commands).toEqual([{ type: "setSectionRange", sectionId: VERSE.id, startTick: 0, endTick: 8 * BAR }]);
    expect(bridge.batches).toEqual([]);
  });
});

describe("a section's menu", () => {
  it("holds Loop, Rename and Remove name, keep music, and nothing that moves a name without its music", async () => {
    await renderSong(song([VERSE]));
    fireEvent.contextMenu(block(/^Verse 1/u));
    const items = within(screen.getByRole("menu", { name: "Section" })).getAllByRole("menuitem");
    expect(items.map((item) => item.textContent)).toEqual(["Loop this section (C)", "Rename…", "Remove name, keep music"]);
  });

  it("opens from Shift-F10 on a section", async () => {
    await renderSong(song([VERSE]));
    await pressKey("F10", { shiftKey: true }, block(/^Verse 1/u));
    expect(screen.getByRole("menu", { name: "Section" })).toBeTruthy();
  });

  it("removes the name and leaves the music", async () => {
    const { bridge, user } = await renderSong(song([VERSE]));
    fireEvent.contextMenu(block(/^Verse 1/u));

    await user.click(screen.getByRole("menuitem", { name: "Remove name, keep music" }));

    expect(bridge.commands).toEqual([{ type: "removeSection", sectionId: VERSE.id }]);
    await waitFor(() => expect(within(rollLane()).queryAllByRole("button")).toEqual([]));
    expect(bridge.batches).toEqual([]);
  });
});

describe("looping a section", () => {
  it("C loops the section clicked, and C again turns the cycle off", async () => {
    const { bridge, user } = await renderSong(song([VERSE, CHORUS]));

    await user.click(block(/^Chorus 1/u));
    await pressKey("c");
    await waitFor(() => expect(block("Chorus 1, bars 5 to 8, looped")).toBeTruthy());
    await pressKey("c");

    expect(sectionCommands(bridge.commands)).toEqual([
      { type: "setCycle", startTick: 4 * BAR, endTick: 8 * BAR },
      { type: "setCycling", on: false },
    ]);
    await waitFor(() => expect(block("Chorus 1, bars 5 to 8")).toBeTruthy());
  });

  it("the ⟲ and the menu's Loop do the same", async () => {
    const { bridge, user } = await renderSong(song([CHORUS]));
    fireEvent.contextMenu(block(/^Chorus 1/u));
    await user.click(screen.getByRole("menuitem", { name: "Loop this section (C)" }));
    await user.click(rollLane().querySelector(".section-loop")!);

    expect(sectionCommands(bridge.commands)).toEqual([
      { type: "setCycle", startTick: 4 * BAR, endTick: 8 * BAR },
      { type: "setCycling", on: false },
    ]);
  });

  it("C works as today when no section is selected, or once notes are picked, or after Esc", async () => {
    const { bridge, user } = await renderSong(song([CHORUS]));
    await pressKey("c");

    await user.click(block(/^Chorus 1/u));
    await pressKey("a", { metaKey: true });
    await pressKey("c");

    await user.click(block(/^Chorus 1/u));
    await pressKey("Escape");
    await pressKey("c");

    expect(sectionCommands(bridge.commands)).toEqual([
      { type: "setCycling", on: true },
      { type: "setCycling", on: false },
      { type: "setCycling", on: true },
    ]);
  });
});

describe("the lane by keyboard and screen reader", () => {
  it("is one stop for Tab, and ← → go from section to section", async () => {
    await renderSong(song([VERSE, CHORUS, section(9, "Outro", 11, 12)]));
    const stops = within(rollLane())
      .getAllByRole("button")
      .filter((each) => each.tabIndex === 0);
    expect(stops.map((each) => each.getAttribute("aria-label"))).toEqual(["Verse 1, bars 1 to 4"]);

    block(/^Verse 1/u).focus();
    await pressKey("ArrowRight", {}, block(/^Verse 1/u));
    expect(document.activeElement).toBe(block(/^Chorus 1/u));
    await pressKey("End", {}, block(/^Chorus 1/u));
    expect(document.activeElement).toBe(block(/^Outro/u));
    await pressKey("ArrowLeft", {}, block(/^Outro/u));
    expect(document.activeElement).toBe(block(/^Chorus 1/u));
    expect(block(/^Chorus 1/u).getAttribute("aria-current")).toBe("true");
  });

  it("names each section with its bars, and a short form shows when it is narrow", async () => {
    await renderSong(song([section(1, "Pre-chorus 1", 1, 1), section(2, "Chorus 1", 2, 9)]));
    expect(block("Pre-chorus 1, bar 1").textContent).toBe("P1");
    expect(block("Chorus 1, bars 2 to 9").textContent).toBe("Chorus 1");
  });
});

describe("the strip on the song map", () => {
  it("shows the same sections, and a click there selects the section in both strips", async () => {
    const { user } = await renderSong(song([VERSE, CHORUS], { clipsShown: true }));
    const [onTheMap] = screen.getAllByRole("list", { name: "Sections" });
    expect(onTheMap).not.toBe(rollLane());

    await user.click(within(onTheMap).getByRole("button", { name: /^Chorus 1/u }));

    expect(within(onTheMap).getByRole("button", { name: /^Chorus 1/u }).getAttribute("aria-current")).toBe("true");
    expect(block(/^Chorus 1/u).getAttribute("aria-current")).toBe("true");
  });

  it("pointing at a section in one strip lights it in the other", async () => {
    const { user } = await renderSong(song([VERSE, CHORUS], { clipsShown: true }));
    const [onTheMap] = screen.getAllByRole("list", { name: "Sections" });
    const lit = () => [...rollLane().querySelectorAll(".is-pointed")].map((each) => each.textContent);

    await user.hover(within(onTheMap!).getByRole("button", { name: /^Chorus 1/u }));
    expect(lit()).toEqual([expect.stringContaining("Chorus 1")]);

    await user.unhover(within(onTheMap!).getByRole("button", { name: /^Chorus 1/u }));
    expect(lit()).toEqual([]);
  });
});
