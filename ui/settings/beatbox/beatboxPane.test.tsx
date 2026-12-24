import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import App from "../../App";
import type { ProjectView } from "../../bridge";
import { createFakeBridge, type FakeHit } from "../../testing/fakeBridge";
import { THE_KITS_PADS } from "../../testing/kitPads";
import { renderLoaded } from "../../testing/renderLoaded";
import { project, useFixedRollSize } from "../../testing/rollFixture";
import { MIC_REFUSED, NO_MICROPHONE } from "../../voiceNotices";
import { NOTHING_TAUGHT, padShown } from "./teaching";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const drums: ProjectView = { ...project, recordInput: "voice" };

async function openBeatbox(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(drums);
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} />);
  act(() => bridge.chooseSettingsFromMenu());
  const window = await screen.findByRole("dialog", { name: "Settings" });
  const user = userEvent.setup();
  await user.click(within(window).getByRole("tab", { name: "Beatbox" }));
  await act(async () => {});
  return { bridge, window, user };
}

const sounds = (window: HTMLElement) => within(window).queryAllByRole("listitem").filter((item) => item.classList.contains("taught-sound"));
const soundNames = (window: HTMLElement) => sounds(window).map((row) => row.getAttribute("aria-label"));
const padsKept = (bridge: Fake) => bridge.taughtSoundsKept.map((sound) => sound.pad);

const THE_KITS_PADS_SHOWN = THE_KITS_PADS.map(padShown);

const boomTsPsh: FakeHit[] = [
  { pad: "kick", seconds: 0.2 },
  { pad: "closed hat", seconds: 0.35 },
  { pad: "snare", seconds: 0.5 },
  { pad: "closed hat", seconds: 0.65 },
  { pad: "kick", seconds: 0.8 },
];

const taughtBoomTsPsh = (fake: Fake) => {
  fake.phraseWillTeach = boomTsPsh;
};

async function teachAPhrase(window: HTMLElement, user: ReturnType<typeof userEvent.setup>, record = "Record a Phrase") {
  await user.click(within(window).getByRole("button", { name: record }));
  await user.click(await within(window).findByRole("button", { name: "Stop" }));
}

async function taughtIn(view: "Track" | "Kit" | "Stacks", setUp: (bridge: Fake) => void = taughtBoomTsPsh) {
  const opened = await openBeatbox(setUp);
  await teachAPhrase(opened.window, opened.user);
  await waitFor(() => expect(sounds(opened.window)).toHaveLength(3));
  await opened.user.click(within(opened.window).getByRole("tab", { name: view }));
  return opened;
}

const shownIn = (window: HTMLElement, view: string) => within(window).getByRole("tabpanel", { name: view });
const placeFor = (window: HTMLElement, view: string, pad: string) => within(shownIn(window, view)).getByRole("group", { name: pad });
const hitsIn = (place: HTMLElement) => within(place).queryAllByRole("button", { name: /, hit \d+$/ }).map((hit) => hit.getAttribute("aria-label"));

function dragged(from: HTMLElement, to: HTMLElement) {
  fireEvent.pointerDown(from, { button: 0 });
  fireEvent.pointerEnter(to);
  fireEvent.pointerUp(to);
}

describe("the Beatbox pane", () => {
  it("with nothing taught says SAW uses its starting guesses, over an empty track", async () => {
    const { window } = await openBeatbox();

    expect(await within(window).findByText(NOTHING_TAUGHT)).toBeTruthy();
    expect(sounds(window)).toHaveLength(0);
    expect(within(shownIn(window, "Track")).getAllByRole("group").map((row) => row.getAttribute("aria-label"))).toEqual([...THE_KITS_PADS_SHOWN].reverse());
  });

  it("with nothing taught names the click on the rim and the long kssshhh on the crash among its starting guesses", async () => {
    const { window } = await openBeatbox();

    expect(await within(window).findByText(/a click on the rim/)).toBeTruthy();
    expect(within(window).getByText(/a long "kssshhh" on the crash/)).toBeTruthy();
  });

  it("names each sound taught by its drum and its colour", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);

    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
    expect(bridge.teachingCalls).toEqual([null]);
    expect((await within(window).findByRole("status")).textContent).toMatch(/listening/i);
    await user.click(within(window).getByRole("button", { name: "Stop" }));

    await waitFor(() => expect(soundNames(window)).toEqual(["Kick · blue", "Closed hat · orange", "Snare · green"]));
    expect(within(sounds(window)[0]).getByText("2 hits")).toBeTruthy();
    expect(within(window).queryByText(NOTHING_TAUGHT)).toBeNull();
  });

  it("opens on Track the first time, and then on the view last used", async () => {
    const { window, user } = await openBeatbox();
    expect(within(window).getByRole("tab", { name: "Track", selected: true })).toBeTruthy();

    await user.click(within(window).getByRole("tab", { name: "Stacks" }));
    await user.click(within(window).getByRole("button", { name: "Done" }));
    cleanup();
    const again = await openBeatbox();

    expect(within(again.window).getByRole("tab", { name: "Stacks", selected: true })).toBeTruthy();
  });
});

describe("the Track view", () => {
  it("shows the phrase as notes on each drum's row, every hit of one sound in its colour", async () => {
    const { window } = await taughtIn("Track");

    expect(hitsIn(placeFor(window, "Track", "Kick"))).toEqual(["Kick · blue, hit 1", "Kick · blue, hit 2"]);
    expect(hitsIn(placeFor(window, "Track", "Closed hat"))).toEqual(["Closed hat · orange, hit 1", "Closed hat · orange, hit 2"]);
    expect(hitsIn(placeFor(window, "Track", "Snare"))).toEqual(["Snare · green, hit 1"]);
    const [first, second] = within(placeFor(window, "Track", "Kick")).getAllByRole("button");
    expect(first.style.getPropertyValue("--sound")).toBe("var(--sound-0)");
    expect(parseFloat(second.style.left)).toBeGreaterThan(parseFloat(first.style.left));
  });

  it("plays a hit clicked", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    await user.click(within(shownIn(window, "Track")).getByRole("button", { name: "Kick · blue, hit 2" }));

    expect(bridge.taughtHitsPlayed).toEqual([[0, 1]]);
  });

  it("keeps a sound moved when one of its notes is dragged to another row, all its notes with it", async () => {
    const { bridge, window } = await taughtIn("Track");

    dragged(within(shownIn(window, "Track")).getByRole("button", { name: "Kick · blue, hit 1" }), placeFor(window, "Track", "Low tom"));

    await waitFor(() => expect(hitsIn(placeFor(window, "Track", "Low tom"))).toEqual(["Low tom · blue, hit 1", "Low tom · blue, hit 2"]));
    expect(hitsIn(placeFor(window, "Track", "Kick"))).toEqual([]);
    expect(padsKept(bridge)).toEqual(["low tom", "closed hat", "snare"]);
    expect(bridge.taughtHitsPlayed).toEqual([]);
  });

  it("keeps a hit split off into a sound of its own from its right-click menu", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    fireEvent.contextMenu(within(shownIn(window, "Track")).getByRole("button", { name: "Closed hat · orange, hit 2" }));
    await user.click(screen.getByRole("menuitem", { name: "This hit is a different sound" }));

    await waitFor(() => expect(soundNames(window)).toEqual(["Kick · blue", "Closed hat · orange", "Snare · green", "Closed hat · yellow"]));
    expect(hitsIn(placeFor(window, "Track", "Closed hat"))).toEqual(["Closed hat · orange, hit 1", "Closed hat · yellow, hit 1"]);
    expect(bridge.taughtSoundsKept.map((sound) => sound.hits.length)).toEqual([2, 1, 1, 1]);
  });

  it("opens a note's menu from the keyboard with Shift-F10", async () => {
    const { bridge, window, user } = await taughtIn("Track");
    within(shownIn(window, "Track")).getByRole("button", { name: "Kick · blue, hit 2" }).focus();

    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(screen.getByRole("menuitem", { name: "This hit is a different sound" }));

    await waitFor(() => expect(bridge.taughtSoundsKept.map((sound) => sound.hits.length)).toEqual([1, 2, 1, 1]));
  });

  it("opens with its rows scrolled to the foot, where the kick is", async () => {
    const tall = vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(598);
    const short = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(260);
    try {
      const { window } = await taughtIn("Track");

      expect(shownIn(window, "Track").querySelector(".teach-track")?.scrollTop).toBe(338);
    } finally {
      tall.mockRestore();
      short.mockRestore();
    }
  });

  it("scrolls its rows to a sound moved to a pad that was out of view", async () => {
    const tall = vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockReturnValue(598);
    const short = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(260);
    try {
      const { window, user } = await taughtIn("Track");

      fireEvent.contextMenu(within(shownIn(window, "Track")).getByRole("button", { name: "Snare · green, hit 1" }));
      await user.click(screen.getByRole("menuitem", { name: "Move this sound to Cowbell" }));

      await waitFor(() => expect(hitsIn(placeFor(window, "Track", "Cowbell"))).toEqual(["Cowbell · green, hit 1"]));
      expect(shownIn(window, "Track").querySelector(".teach-track")?.scrollTop).toBe(208);
    } finally {
      tall.mockRestore();
      short.mockRestore();
    }
  });

  it("offers every other pad of the kit in its menu, in the kit's order under one heading", async () => {
    const { window } = await taughtIn("Track");

    fireEvent.contextMenu(within(shownIn(window, "Track")).getByRole("button", { name: "Snare · green, hit 1" }));

    const offered = within(screen.getByRole("menu")).getByRole("group", { name: "Move this sound to" });
    const others = THE_KITS_PADS_SHOWN.filter((pad) => pad !== "Snare");
    expect(within(offered).getAllByRole("menuitem").map((item) => item.getAttribute("aria-label"))).toEqual(others.map((pad) => `Move this sound to ${pad}`));
    expect(within(offered).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(others);
  });

  it("moves a sound to a hand-percussion pad from the menu, and shows it on that pad's row", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    fireEvent.contextMenu(within(shownIn(window, "Track")).getByRole("button", { name: "Snare · green, hit 1" }));
    await user.click(screen.getByRole("menuitem", { name: "Move this sound to Cowbell" }));

    await waitFor(() => expect(hitsIn(placeFor(window, "Track", "Cowbell"))).toEqual(["Cowbell · green, hit 1"]));
    expect(padsKept(bridge)).toEqual(["kick", "closed hat", "cowbell"]);
  });

  it("moves through its menu with the arrow keys", async () => {
    const { bridge, window, user } = await taughtIn("Track");
    within(shownIn(window, "Track")).getByRole("button", { name: "Kick · blue, hit 1" }).focus();

    await user.keyboard("{Shift>}{F10}{/Shift}{ArrowDown}{ArrowDown}{Enter}");

    await waitFor(() => expect(padsKept(bridge)).toEqual(["snare", "closed hat", "snare"]));
  });

  it("moves a sound from the menu too, and offers no split for a sound's only hit", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    fireEvent.contextMenu(within(shownIn(window, "Track")).getByRole("button", { name: "Snare · green, hit 1" }));
    expect(screen.getByRole<HTMLButtonElement>("menuitem", { name: "This hit is a different sound" }).disabled).toBe(true);
    expect(screen.queryByRole("menuitem", { name: "Move this sound to Snare" })).toBeNull();
    await user.click(screen.getByRole("menuitem", { name: "Move this sound to Clap" }));

    await waitFor(() => expect(padsKept(bridge)).toEqual(["kick", "closed hat", "clap"]));
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("the Kit view", () => {
  it("shows a dot on each drum for each sound on it", async () => {
    const { window } = await taughtIn("Kit");

    expect(within(placeFor(window, "Kit", "Kick")).getByRole("button", { name: "Kick, 1 sound" })).toBeTruthy();
    expect(within(placeFor(window, "Kit", "Kick")).getByRole("button", { name: "Kick · blue, 2 hits" })).toBeTruthy();
    expect(within(placeFor(window, "Kit", "Clap")).getByRole("button", { name: "Clap, 0 sounds" })).toBeTruthy();
    expect(within(shownIn(window, "Kit")).getAllByRole("group").map((piece) => piece.getAttribute("aria-label"))).toEqual(THE_KITS_PADS_SHOWN);
  });

  it("keeps a sound moved when its dot is dragged onto the cowbell or a cymbal", async () => {
    const { bridge, window } = await taughtIn("Kit");

    dragged(within(placeFor(window, "Kit", "Snare")).getByRole("button", { name: "Snare · green, 1 hit" }), placeFor(window, "Kit", "Cowbell"));
    await waitFor(() => expect(within(placeFor(window, "Kit", "Cowbell")).getByRole("button", { name: "Cowbell · green, 1 hit" })).toBeTruthy());
    dragged(within(placeFor(window, "Kit", "Closed hat")).getByRole("button", { name: "Closed hat · orange, 2 hits" }), placeFor(window, "Kit", "Crash"));

    await waitFor(() => expect(padsKept(bridge)).toEqual(["kick", "crash", "cowbell"]));
  });

  it("moves a sound from its dot's menu, which has no hit to split", async () => {
    const { bridge, window, user } = await taughtIn("Kit");

    fireEvent.contextMenu(within(placeFor(window, "Kit", "Kick")).getByRole("button", { name: "Kick · blue, 2 hits" }));
    expect(screen.queryByRole("menuitem", { name: "This hit is a different sound" })).toBeNull();
    await user.click(screen.getByRole("menuitem", { name: "Move this sound to Mid tom" }));

    await waitFor(() => expect(padsKept(bridge)).toEqual(["mid tom", "closed hat", "snare"]));
  });

  it("names a renamed sound on its dot too", async () => {
    const { window, user } = await taughtIn("Kit");

    await user.dblClick(within(window).getByRole("button", { name: "Rename Kick · blue" }));
    await user.keyboard("{Control>}a{/Control}boom{Enter}");

    expect(await within(placeFor(window, "Kit", "Kick")).findByRole("button", { name: "boom, 2 hits" })).toBeTruthy();
  });

  it("plays a drum's sounds when it is clicked, and a sound when its dot is", async () => {
    const { bridge, window, user } = await taughtIn("Kit");

    await user.click(within(placeFor(window, "Kit", "Snare")).getByRole("button", { name: "Snare, 1 sound" }));
    await user.click(within(placeFor(window, "Kit", "Kick")).getByRole("button", { name: "Kick · blue, 2 hits" }));

    expect(bridge.taughtPadsPlayed).toEqual(["snare"]);
    expect(bridge.taughtSoundsPlayed).toEqual([0]);
  });

  it("keeps a sound moved when its dot is dragged onto another drum", async () => {
    const { bridge, window } = await taughtIn("Kit");

    dragged(within(placeFor(window, "Kit", "Closed hat")).getByRole("button", { name: "Closed hat · orange, 2 hits" }), placeFor(window, "Kit", "Open hat"));

    await waitFor(() => expect(within(placeFor(window, "Kit", "Open hat")).getByRole("button", { name: "Open hat · orange, 2 hits" })).toBeTruthy());
    expect(padsKept(bridge)).toEqual(["kick", "open hat", "snare"]);
  });
});

describe("the Stacks view", () => {
  it("stacks each hit on the drum it landed on, in its sound's colour", async () => {
    const { window } = await taughtIn("Stacks");

    expect(hitsIn(placeFor(window, "Stacks", "Kick"))).toEqual(["Kick · blue, hit 1", "Kick · blue, hit 2"]);
    expect(hitsIn(placeFor(window, "Stacks", "Clap"))).toEqual([]);
    expect(within(shownIn(window, "Stacks")).getAllByRole("group").map((column) => column.getAttribute("aria-label"))).toEqual(THE_KITS_PADS_SHOWN);
  });

  it("plays a block clicked, and keeps a sound moved when a block is dragged to another drum", async () => {
    const { bridge, window, user } = await taughtIn("Stacks");
    await user.click(within(placeFor(window, "Stacks", "Snare")).getByRole("button", { name: "Snare · green, hit 1" }));

    dragged(within(placeFor(window, "Stacks", "Snare")).getByRole("button", { name: "Snare · green, hit 1" }), placeFor(window, "Stacks", "Clap"));

    await waitFor(() => expect(hitsIn(placeFor(window, "Stacks", "Clap"))).toEqual(["Clap · green, hit 1"]));
    expect(bridge.taughtHitsPlayed).toEqual([[2, 0]]);
    expect(padsKept(bridge)).toEqual(["kick", "closed hat", "clap"]);
  });

  it("keeps a block split off into a sound of its own", async () => {
    const { bridge, window, user } = await taughtIn("Stacks");

    fireEvent.contextMenu(within(placeFor(window, "Stacks", "Kick")).getByRole("button", { name: "Kick · blue, hit 1" }));
    await user.click(screen.getByRole("menuitem", { name: "This hit is a different sound" }));

    await waitFor(() => expect(hitsIn(placeFor(window, "Stacks", "Kick"))).toEqual(["Kick · yellow, hit 1", "Kick · blue, hit 1"]));
    expect(bridge.taughtSoundsKept).toHaveLength(4);
  });
});

describe("the taught sounds", () => {
  it("keeps a sound renamed by double-clicking its name, and Escape leaves it as it was", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    await user.dblClick(within(sounds(window)[2]).getByText("Snare · green"));
    await user.keyboard("{Escape}");
    expect(soundNames(window)[2]).toBe("Snare · green");
    await user.dblClick(within(sounds(window)[2]).getByText("Snare · green"));
    await user.clear(within(window).getByRole("textbox", { name: "Name for Snare · green" }));
    await user.type(within(window).getByRole("textbox", { name: "Name for Snare · green" }), "pencil tap{Enter}");

    await waitFor(() => expect(soundNames(window)[2]).toBe("pencil tap"));
    expect(bridge.taughtSoundsKept[2].name).toBe("pencil tap");
    expect(within(placeFor(window, "Track", "Snare")).getByRole("button", { name: "pencil tap, hit 1" })).toBeTruthy();
  });

  it("keeps a sound deleted", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    await user.click(within(window).getByRole("button", { name: "Delete Kick · blue" }));

    await waitFor(() => expect(soundNames(window)).toEqual(["Closed hat · orange", "Snare · green"]));
    expect(padsKept(bridge)).toEqual(["closed hat", "snare"]);
    expect(hitsIn(placeFor(window, "Track", "Kick"))).toEqual([]);
  });

  it("joins a second phrase's sounds to the taught sounds they match, adding only the new ones", async () => {
    const { bridge, window, user } = await taughtIn("Track");
    bridge.phraseWillTeach = [
      { pad: "kick", seconds: 0.1, like: 0 },
      { pad: "snare", seconds: 0.3, like: 2 },
      { pad: "open hat", seconds: 0.5 },
    ];

    await teachAPhrase(window, user);

    await waitFor(() => expect(soundNames(window)).toEqual(["Kick · blue", "Closed hat · orange", "Snare · green", "Open hat · yellow"]));
    expect(hitsIn(placeFor(window, "Track", "Kick"))).toEqual(["Kick · blue, hit 1", "Kick · blue, hit 2", "Kick · blue, hit 3"]);
    expect(hitsIn(placeFor(window, "Track", "Snare"))).toEqual(["Snare · green, hit 1", "Snare · green, hit 2"]);
  });

  it("teaches one drum at a time: a drum picked first gets every hit of the phrase", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    const track = await within(window).findByRole("tabpanel", { name: "Track" });

    await user.click(within(track).getByRole("button", { name: "Snare" }));
    expect(within(window).getByText(/Every hit you record is taught as your snare/)).toBeTruthy();
    await teachAPhrase(window, user, "Record Snare Only");

    expect(bridge.teachingCalls).toEqual(["snare"]);
    await waitFor(() => expect(soundNames(window)).toEqual(["Snare · blue"]));
    expect(hitsIn(placeFor(window, "Track", "Snare"))).toHaveLength(5);
  });

  it("teaches a hand-percussion pad alone when it is picked first", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    await user.click(within(window).getByRole("tab", { name: "Kit" }));

    await user.click(within(placeFor(window, "Kit", "Cowbell")).getByRole("button", { name: "Cowbell, 0 sounds" }));
    await teachAPhrase(window, user, "Record Cowbell Only");

    expect(bridge.teachingCalls).toEqual(["cowbell"]);
    await waitFor(() => expect(soundNames(window)).toEqual(["Cowbell · blue"]));
  });

  it("picks a drum from the Kit too, and Record Any Drum lets it go", async () => {
    const { window, user } = await openBeatbox();
    await user.click(within(window).getByRole("tab", { name: "Kit" }));

    await user.click(within(placeFor(window, "Kit", "Open hat")).getByRole("button", { name: "Open hat, 0 sounds" }));
    expect(within(window).getByRole("button", { name: "Record Open Hat Only" })).toBeTruthy();
    await user.click(within(window).getByRole("button", { name: "Record Any Drum" }));

    expect(within(window).getByRole("button", { name: "Record a Phrase" })).toBeTruthy();
  });

  it("changes and plays nothing while it listens, so the speakers stay out of the phrase", async () => {
    const { bridge, window, user } = await taughtIn("Track");

    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));

    await waitFor(() => expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Kick · blue, hit 1" }).disabled).toBe(true));
    expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Delete Kick · blue" }).disabled).toBe(true);
    dragged(within(window).getByRole("button", { name: "Kick · blue, hit 1" }), placeFor(window, "Track", "Clap"));
    fireEvent.contextMenu(within(window).getByRole("button", { name: "Kick · blue, hit 1" }));
    expect(screen.queryByRole("menu")).toBeNull();
    expect(padsKept(bridge)).toEqual(["kick", "closed hat", "snare"]);
  });
});

describe("the Beatbox pane's words", () => {
  it("says when the phrase had no hits", async () => {
    const { window, user } = await openBeatbox();

    await teachAPhrase(window, user);

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW heard no hits: beatbox a little louder or nearer the mic, then try again");
    expect(sounds(window)).toHaveLength(0);
  });

  it("says when there is no microphone, and listens for nothing", async () => {
    const { window, user } = await openBeatbox((fake) => {
      fake.teachingAnswer = "noMicrophone";
    });

    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));

    expect((await within(window).findByRole("alert")).textContent).toBe(NO_MICROPHONE);
    expect(within(window).queryByRole("status")).toBeNull();
  });

  it("says how to let SAW hear the mic when it was refused", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    bridge.stopTeaching = async () => ({ ended: "micRefused", taught: bridge.taughtView() });

    await teachAPhrase(window, user);

    expect((await within(window).findByRole("alert")).textContent).toBe(MIC_REFUSED);
  });

  it("shows why the taught sounds can't be read, and teaches nothing", async () => {
    const { window } = await openBeatbox((fake) => {
      fake.taughtSoundsKept = [{ id: 4, pad: "kick", colour: 0, name: null, hits: [{ phrase: 0, seconds: 0.2 }] }];
      fake.taughtSoundsRefused = "The taught sounds file is from a newer SAW";
    });

    expect(await within(window).findByText("The taught sounds file is from a newer SAW")).toBeTruthy();
    expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Record a Phrase" }).disabled).toBe(true);
    expect(within(window).queryByRole("tabpanel", { name: "Track" })).toBeNull();
  });

  it("says a change refused", async () => {
    const { bridge, window, user } = await taughtIn("Track");
    bridge.taughtSoundsRefused = "SAW could not keep your taught sounds";

    await user.click(within(window).getByRole("button", { name: "Delete Kick · blue" }));

    expect((await within(window).findByRole("alert")).textContent).toBe("SAW could not keep your taught sounds");
  });

  it("says to stop recording first when a voice take has the mic", async () => {
    const { window, user } = await openBeatbox((fake) => {
      fake.teachingAnswer = "recording";
    });

    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));

    expect((await within(window).findByRole("alert")).textContent).toBe("Stop recording first: the mic is taking a take");
  });

  it("lets go of the mic when Settings closes before listening has started", async () => {
    const { bridge, window, user } = await openBeatbox();
    let answer: (answered: "listening") => void = () => {};
    bridge.startTeaching = (onPad) => {
      bridge.teachingCalls.push(onPad);
      return new Promise((resolve) => {
        answer = resolve;
      });
    };
    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
    await user.click(within(window).getByRole("button", { name: "Done" }));

    await act(async () => answer("listening"));

    expect(bridge.teachingCancelled).toBe(1);
  });

  it("lets go of the mic when Settings closes mid-phrase", async () => {
    const { bridge, window, user } = await openBeatbox();
    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));

    await user.click(within(window).getByRole("button", { name: "Done" }));

    expect(bridge.teachingCancelled).toBe(1);
  });
});

describe("the nudge after a beatbox take", () => {
  it("opens Settings on the Beatbox pane when some hits didn't clearly match", async () => {
    const bridge = createFakeBridge(drums);
    await renderLoaded(<App bridge={bridge} />);
    const user = userEvent.setup();

    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 8, unclear: 3 } }));
    await user.click(screen.getByRole("button", { name: "Teach Your Sounds…" }));

    const window = await screen.findByRole("dialog", { name: "Settings" });
    expect(within(within(window).getByRole("tablist", { name: "Panes" })).getByRole("tab", { selected: true }).textContent).toBe("Beatbox");
    expect(within(window).getByRole("button", { name: "Record a Phrase" })).toBeTruthy();
  });

  it("is not offered when every hit matched, nor after a hum", async () => {
    const bridge = createFakeBridge(drums);
    await renderLoaded(<App bridge={bridge} />);

    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 8, unclear: 0 } }));
    expect(screen.queryByRole("button", { name: "Teach Your Sounds…" })).toBeNull();

    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "2 notes left out", beatbox: null }));
    expect(screen.queryByRole("button", { name: "Teach Your Sounds…" })).toBeNull();
  });

  const aTake = (fake: Fake) => {
    fake.takeKept = {
      track: "Drums",
      hits: [
        { seconds: 0, pad: "kick", sound: null, colour: null, unclear: false },
        { seconds: 0.25, pad: "closed hat", sound: null, colour: null, unclear: false },
        { seconds: 0.5, pad: "kick", sound: null, colour: null, unclear: true },
        { seconds: 0.75, pad: "closed hat", sound: null, colour: null, unclear: false },
      ],
    };
  };

  async function nudgedOntoTheTake(setUp: (bridge: Fake) => void = aTake) {
    const bridge = createFakeBridge(drums);
    setUp(bridge);
    await renderLoaded(<App bridge={bridge} />);
    const user = userEvent.setup();
    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 4, unclear: 1 } }));
    await user.click(screen.getByRole("button", { name: "Teach Your Sounds…" }));
    const window = await screen.findByRole("dialog", { name: "Settings" });
    const take = await within(window).findByRole("region", { name: "Your take on Drums" });
    return { bridge, window, take, user };
  }

  const takeHitsOn = (take: HTMLElement, pad: string) => within(within(take).getByRole("group", { name: pad })).queryAllByRole("button").map((hit) => hit.getAttribute("aria-label"));

  it("opens on the take just made: its hits on their drums, the unclear one marked", async () => {
    const { take } = await nudgedOntoTheTake();

    expect(takeHitsOn(take, "Kick")).toEqual(["Hit 1, Kick", "Hit 3, Kick, unclear"]);
    expect(takeHitsOn(take, "Closed hat")).toEqual(["Hit 2, Closed hat", "Hit 4, Closed hat"]);
    expect(within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }).classList.contains("is-unclear")).toBe(true);
    expect(within(take).getByText(/1 hit didn't clearly match a sound/)).toBeTruthy();
  });

  it("plays a hit of the take when it is clicked", async () => {
    const { bridge, take, user } = await nudgedOntoTheTake();

    await user.click(within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }));

    expect(bridge.takeHitsPlayed).toEqual([2]);
  });

  it("teaches a hit dragged onto a drum, which then shows it there as clear, among the sounds taught", async () => {
    const { bridge, window, take } = await nudgedOntoTheTake();

    dragged(within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }), within(take).getByRole("group", { name: "Snare" }));

    await waitFor(() => expect(takeHitsOn(take, "Snare")).toEqual(["Hit 3, Snare"]));
    expect(bridge.takeHitsTaught).toEqual([[2, "snare"]]);
    expect(soundNames(window)).toHaveLength(1);
  });

  it("teaches a hit from its menu, from the keyboard", async () => {
    const { bridge, take, user } = await nudgedOntoTheTake();
    within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }).focus();

    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(screen.getByRole("menuitem", { name: "This hit is a Snare" }));

    expect(bridge.takeHitsTaught).toEqual([[2, "snare"]]);
  });

  it("has a row for every pad of the kit, and teaches a hit onto the rim from its menu's one list", async () => {
    const { bridge, take, user } = await nudgedOntoTheTake();
    expect(within(take).getAllByRole("group").map((row) => row.getAttribute("aria-label"))).toEqual([...THE_KITS_PADS_SHOWN].reverse());

    fireEvent.contextMenu(within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }));
    const offered = within(screen.getByRole("menu")).getByRole("group", { name: "This hit is" });
    expect(within(offered).getAllByRole("menuitem").map((item) => item.textContent)).toEqual(THE_KITS_PADS_SHOWN.filter((pad) => pad !== "Kick"));
    await user.click(within(offered).getByRole("menuitem", { name: "This hit is a Rim" }));

    await waitFor(() => expect(takeHitsOn(take, "Rim")).toEqual(["Hit 3, Rim"]));
    expect(bridge.takeHitsTaught).toEqual([[2, "rim"]]);
  });

  it("lands the take again at Done, shows the project that gives, and takes the nudge away", async () => {
    const { bridge, user } = await nudgedOntoTheTake((fake) => {
      aTake(fake);
      fake.takeFixedGives = { ...drums, tempoBpm: 97 };
    });

    await user.click(screen.getByRole("button", { name: "Done" }));

    await waitFor(() => expect(bridge.takesFixed).toBe(1));
    await waitFor(() => expect((screen.getByLabelText("Tempo") as HTMLInputElement).value).toBe("97"));
    expect(screen.queryByRole("button", { name: "Teach Your Sounds…" })).toBeNull();
    expect(screen.queryByText(/didn't clearly match/)).toBeNull();
  });

  it("lands the take again when Settings is closed with Escape", async () => {
    const { bridge, user } = await nudgedOntoTheTake();

    await user.keyboard("{Escape}");

    await waitFor(() => expect(bridge.takesFixed).toBe(1));
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });

  it("shows no take and lands none when Settings is opened from the menu", async () => {
    const { bridge, window, user } = await openBeatbox(aTake);

    expect(within(window).queryByRole("region", { name: "Your take on Drums" })).toBeNull();
    await user.click(within(window).getByRole("button", { name: "Done" }));

    expect(bridge.takesFixed).toBe(0);
  });

  it("leaves Settings from the menu opening on General", async () => {
    const bridge = createFakeBridge(drums);
    await renderLoaded(<App bridge={bridge} />);
    const user = userEvent.setup();
    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 8, unclear: 3 } }));
    await user.click(screen.getByRole("button", { name: "Teach Your Sounds…" }));
    await user.click(screen.getByRole("button", { name: "Done" }));

    act(() => bridge.chooseSettingsFromMenu());

    const window = await screen.findByRole("dialog", { name: "Settings" });
    expect(within(within(window).getByRole("tablist", { name: "Panes" })).getByRole("tab", { selected: true }).textContent).toBe("General");
  });
});
