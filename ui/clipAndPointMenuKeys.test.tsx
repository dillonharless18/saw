import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import type { CurvePoint, ProjectView } from "./bridge";
import { blockNamed, pressBlock } from "./testing/clipStrip";
import { clipOverBars, createFakeBridge, emptyProject, track } from "./testing/fakeBridge";
import { renderLoaded } from "./testing/renderLoaded";
import { GUTTER, project, useFixedRollSize } from "./testing/rollFixture";
import { createScriptedProvider } from "./testing/scriptedProvider";

const MENU_WIDTH = 180;
const MENU_HEIGHT = 90;

beforeEach(() => {
  useFixedRollSize();
  const measured = HTMLElement.prototype.getBoundingClientRect;
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    return this.classList.contains("clip-menu") ? new DOMRect(0, 0, MENU_WIDTH, MENU_HEIGHT) : measured.call(this);
  });
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const BAR = emptyProject.ticksPerBar;
const BEYOND_THE_CORNER = () => ({ clientX: window.innerWidth + 500, clientY: window.innerHeight + 500 });

const wholeInTheWindow = (shown: HTMLElement) => {
  const left = parseFloat(shown.style.left);
  const top = parseFloat(shown.style.top);
  return left >= 0 && top >= 0 && left + MENU_WIDTH <= window.innerWidth && top + MENU_HEIGHT <= window.innerHeight;
};

const focused = () => document.activeElement?.textContent;

describe("the clip menu and its list of tracks", () => {
  const song: ProjectView = {
    ...emptyProject,
    lengthBars: 8,
    lengthTicks: 8 * BAR,
    tracks: [track(1, "Synth", { clips: [clipOverBars(1, "Verse", 1, 2, BAR)] }), track(2, "Keys"), track(3, "Pad")],
  };

  async function openOnVerse(at = { clientX: 300, clientY: 30 }) {
    const bridge = createFakeBridge(song);
    await renderLoaded(<App bridge={bridge} createProvider={() => createScriptedProvider()} />);
    await pressBlock("Verse");
    await act(async () => {
      fireEvent.contextMenu(blockNamed("Verse"), at);
    });
    return { bridge, user: userEvent.setup() };
  }

  const clipMenu = () => screen.queryByRole("menu", { name: "Clip" });

  it("moves between its items with the arrows, Home and End, past the one it greys out", async () => {
    const { user } = await openOnVerse();
    expect(focused()).toBe("Move to track…");

    await user.keyboard("{ArrowDown}");
    expect(focused()).toBe("Copy to track…");
    await user.keyboard("{ArrowDown}");
    expect(focused()).toBe("Move to track…");
    await user.keyboard("{ArrowUp}");
    expect(focused()).toBe("Copy to track…");
    await user.keyboard("{Home}");
    expect(focused()).toBe("Move to track…");
    await user.keyboard("{End}");
    expect(focused()).toBe("Copy to track…");
  });

  it("closes on Tab", async () => {
    const { user } = await openOnVerse();

    await user.keyboard("{Tab}");

    expect(clipMenu()).toBeNull();
  });

  it("lists the tracks with the keyboard on the first, moves between them, and closes on Tab", async () => {
    const { user } = await openOnVerse();

    await user.keyboard("{Enter}");
    const list = screen.getByRole("menu", { name: "Move to track" });
    expect(within(list).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(["Keys", "Pad"]);
    expect(focused()).toBe("Keys");
    await user.keyboard("{End}");
    expect(focused()).toBe("Pad");
    await user.keyboard("{ArrowDown}");
    expect(focused()).toBe("Keys");
    await user.keyboard("{Tab}");

    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("is wholly in the window when opened at its bottom right corner, and so is its list of tracks", async () => {
    const { user } = await openOnVerse(BEYOND_THE_CORNER());

    expect(wholeInTheWindow(clipMenu()!)).toBe(true);
    await user.keyboard("{Enter}");
    expect(wholeInTheWindow(screen.getByRole("menu", { name: "Move to track" }))).toBe(true);
  });
});

describe("an automation point's menu and its Set value form", () => {
  const twoPoints: CurvePoint[] = [
    { tick: project.ticksPerBar, value: 0.5 },
    { tick: 2 * project.ticksPerBar, value: 1 },
  ];
  const withSynth: ProjectView = { ...project, tracks: [track(1, "Synth", { volumeCurve: twoPoints })] };

  async function openOnThePoint(at = { clientX: GUTTER + 100, clientY: 24 }) {
    const bridge = createFakeBridge(withSynth);
    await renderLoaded(<App bridge={bridge} />);
    await act(async () => {
      fireEvent.click(within(screen.getByRole("toolbar", { name: "Show lanes" })).getByRole("button", { name: "Volume" }));
    });
    await act(async () => {
      fireEvent.contextMenu(screen.getByRole("button", { name: /^Volume point at 2\.1/ }), at);
    });
    return { bridge, user: userEvent.setup() };
  }

  const pointMenu = () => screen.queryByRole("menu", { name: /^Volume point at 2\.1\.000/ });

  it("moves between its items with the arrows, Home and End", async () => {
    const { user } = await openOnThePoint();
    expect(focused()).toBe("Delete point");

    await user.keyboard("{ArrowDown}");
    expect(focused()).toBe("Set value…");
    await user.keyboard("{ArrowDown}");
    expect(focused()).toBe("Delete point");
    await user.keyboard("{End}");
    expect(focused()).toBe("Set value…");
    await user.keyboard("{Home}");
    expect(focused()).toBe("Delete point");
    await user.keyboard("{ArrowUp}");
    expect(focused()).toBe("Set value…");
  });

  it.each(["{Tab}", "{Escape}"])("closes on %s", async (key) => {
    const { user } = await openOnThePoint();

    await user.keyboard(key);

    expect(pointMenu()).toBeNull();
  });

  it("is wholly in the window when opened at its bottom right corner, and so is the Set value form", async () => {
    const { user } = await openOnThePoint(BEYOND_THE_CORNER());

    expect(wholeInTheWindow(pointMenu()!)).toBe(true);
    await user.keyboard("{ArrowDown}{Enter}");
    expect(wholeInTheWindow(screen.getByRole("dialog", { name: /^Set the volume point at 2\.1\.000/ }))).toBe(true);
  });
});
