import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../App";
import type { ProjectView } from "../bridge";
import { createFakeBridge } from "../testing/fakeBridge";
import { renderLoaded } from "../testing/renderLoaded";
import { click, onLow, project, useFixedRollSize } from "../testing/rollFixture";
import { allRules, declares, rule } from "../testing/themeRules";
import { CONTRAST_RULES, stackName } from "../themeContrast";
import { APPLY_CHANGES, APPLY_QUESTION } from "./ApplyToTakeDialog";
import { firstPlaceIn, WIDEST } from "./TeachSoundsWindow";
import { OPENS_TEACH_YOUR_SOUNDS, TEACH_YOUR_SOUNDS } from "./teachSoundsState";
import { NOTHING_IN_THE_TAKE_CHANGED } from "./useTeachSoundsWindow";

beforeEach(useFixedRollSize);
beforeEach(() => localStorage.clear());
afterEach(cleanup);

type Fake = ReturnType<typeof createFakeBridge>;

const drums: ProjectView = { ...project, recordInput: "voice" };
const NUDGE = /didn't clearly match/;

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

async function rendered(setUp: (bridge: Fake) => void = () => {}) {
  const bridge = createFakeBridge(drums);
  setUp(bridge);
  await renderLoaded(<App bridge={bridge} />);
  return { bridge, user: userEvent.setup() };
}

const theWindow = () => screen.findByRole("dialog", { name: TEACH_YOUR_SOUNDS });
const noWindow = () => expect(screen.queryByRole("dialog", { name: TEACH_YOUR_SOUNDS })).toBeNull();
const closeButton = (window: HTMLElement) => within(window).getByRole("button", { name: `Close ${TEACH_YOUR_SOUNDS}` });
const theQuestion = () => screen.queryByRole("alertdialog", { name: APPLY_QUESTION });
const nudgeButton = () => screen.queryByRole("button", { name: OPENS_TEACH_YOUR_SOUNDS });

async function openedFromTheMenu(setUp: (bridge: Fake) => void = () => {}) {
  const app = await rendered(setUp);
  act(() => app.bridge.chooseTeachSoundsFromMenu());
  const window = await theWindow();
  await act(async () => {});
  return { ...app, window };
}

async function openedOnTheTake(setUp: (bridge: Fake) => void = aTake) {
  const app = await rendered(setUp);
  await act(async () => app.bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 4, unclear: 1 } }));
  await app.user.click(nudgeButton()!);
  const window = await theWindow();
  const take = await within(window).findByRole("region", { name: "Your take on Drums" });
  return { ...app, window, take };
}

function dragged(from: HTMLElement, to: HTMLElement) {
  fireEvent.pointerDown(from, { button: 0 });
  fireEvent.pointerEnter(to);
  fireEvent.pointerUp(to);
}

async function teachTheUnclearHit(take: HTMLElement, user: ReturnType<typeof userEvent.setup>) {
  within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }).focus();
  await user.keyboard("{Shift>}{F10}{/Shift}");
  await user.click(screen.getByRole("menuitem", { name: "This hit is a Snare" }));
  await within(take).findByRole("button", { name: "Hit 3, Snare" });
}

async function taughtThenAskedToClose(setUp: (bridge: Fake) => void = aTake) {
  const opened = await openedOnTheTake(setUp);
  await teachTheUnclearHit(opened.take, opened.user);
  await opened.user.click(closeButton(opened.window));
  const question = await screen.findByRole("alertdialog", { name: APPLY_QUESTION });
  return { ...opened, question };
}

describe("the Teach Your Sounds window", () => {
  it("opens from View ▸ Teach Your Sounds… as a window that does not block SAW", async () => {
    const { window } = await openedFromTheMenu();

    expect(window.getAttribute("aria-modal")).toBe("false");
    expect(within(window).getByRole("heading", { level: 2 }).textContent).toBe(TEACH_YOUR_SOUNDS);
    expect(within(window).getByRole("button", { name: "Record a Phrase" })).toBeTruthy();
    expect(window.closest("[inert]")).toBeNull();
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });

  it("opens from the last entry in Settings' list, which is no pane and closes Settings", async () => {
    const { bridge, user } = await rendered();
    act(() => bridge.chooseSettingsFromMenu());
    const settings = await screen.findByRole("dialog", { name: "Settings" });
    expect(within(settings).queryByRole("tab", { name: /Beatbox|Teach/ })).toBeNull();

    await user.click(within(settings).getByRole("button", { name: OPENS_TEACH_YOUR_SOUNDS }));

    expect(await theWindow()).toBeTruthy();
    expect(screen.queryByRole("dialog", { name: "Settings" })).toBeNull();
  });

  it("is one window: chosen again from the menu it stays and takes the keyboard", async () => {
    const { bridge, window } = await openedFromTheMenu();
    (document.activeElement as HTMLElement).blur();

    act(() => bridge.chooseTeachSoundsFromMenu());

    expect(screen.getAllByRole("dialog", { name: TEACH_YOUR_SOUNDS })).toEqual([window]);
    await waitFor(() => expect(document.activeElement).toBe(window));
  });

  it("does not open from the menu while Settings is up", async () => {
    const { bridge } = await rendered();
    act(() => bridge.chooseSettingsFromMenu());
    await screen.findByRole("dialog", { name: "Settings" });

    act(() => bridge.chooseTeachSoundsFromMenu());

    noWindow();
  });

  it("closes with its close button, and with Escape while the keyboard is in it", async () => {
    const { bridge, window, user } = await openedFromTheMenu();
    await user.click(closeButton(window));
    noWindow();

    act(() => bridge.chooseTeachSoundsFromMenu());
    const again = await theWindow();
    await waitFor(() => expect(document.activeElement).toBe(again));
    await user.keyboard("{Escape}");

    noWindow();
  });

  it("keeps Escape for a menu open in it", async () => {
    const { window, take, user } = await openedOnTheTake();
    within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }).focus();
    await user.keyboard("{Shift>}{F10}{/Shift}");

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("menu")).toBeNull();
    expect(screen.getByRole("dialog", { name: TEACH_YOUR_SOUNDS })).toBe(window);
  });
});

describe("SAW while the Teach Your Sounds window is open", () => {
  it("plays and stops on Space, even with the keyboard on a button in the window", async () => {
    const { bridge, window, user } = await openedFromTheMenu();
    within(window).getByRole("button", { name: "Record a Phrase" }).focus();

    await user.keyboard(" ");
    await user.keyboard(" ");

    expect(bridge.toggleCalls).toBe(2);
    expect(bridge.teachingCalls).toEqual([]);
  });

  it("leaves the piano roll and the toolbar in reach", async () => {
    const { bridge, user } = await openedFromTheMenu();
    const roll = screen.getByLabelText("Piano roll");
    expect(roll.closest("[inert]")).toBeNull();

    await click(roll, onLow);
    await user.click(screen.getByRole("button", { name: "Play" }));

    expect(screen.getByRole("status", { name: "Selected notes" })).toBeTruthy();
    expect(bridge.toggleCalls).toBe(1);
    expect(await theWindow()).toBeTruthy();
  });

  it("changes the view on Left and Right on Track, Kit and Stacks, and leaves the selected notes where they are", async () => {
    const { bridge, window, user } = await openedFromTheMenu();
    await click(screen.getByLabelText("Piano roll"), onLow);
    expect(screen.getByRole("status", { name: "Selected notes" })).toBeTruthy();
    within(window).getByRole("tab", { name: "Track" }).focus();

    await user.keyboard("{ArrowRight}");

    expect(within(window).getByRole("tab", { selected: true }).textContent).toBe("Kit");
    expect(bridge.commands).toEqual([]);
  });

  it("opens SAW's other floating windows over it, since it is the wide one", () => {
    const shared = allRules().find(({ selectors }) => selectors.includes(".teach-window") && selectors.includes(".drawn-window"))!;
    expect(shared.body).toMatch(/\sz-index:\s*5;/);
    const app = readFileSync(join(__dirname, "..", "App.tsx"), "utf8");
    expect(app.indexOf("<TeachSoundsWindow")).toBeGreaterThan(-1);
    expect(app.indexOf("<TeachSoundsWindow")).toBeLessThan(app.indexOf("<DrawnEffectWindow"));
    expect(app.indexOf("<TeachSoundsWindow")).toBeLessThan(app.indexOf("<SoundSettingsWindow"));
  });

  it("keeps the File menu working", async () => {
    const { bridge } = await openedFromTheMenu();

    await act(async () => bridge.chooseFromFileMenu("save"));

    expect(bridge.saveCalls.length).toBe(1);
  });
});

describe("closing the Teach Your Sounds window", () => {
  it("asks nothing and changes nothing when it was opened from the menu, though a take waits", async () => {
    const { bridge, window, user } = await openedFromTheMenu(aTake);
    expect(within(window).queryByRole("region", { name: "Your take on Drums" })).toBeNull();

    await user.click(closeButton(window));

    noWindow();
    expect(theQuestion()).toBeNull();
    expect(bridge.takesFixed).toBe(0);
  });

  it("asks nothing, changes nothing and leaves the nudge when nothing was taught on the take", async () => {
    const { bridge, window, user } = await openedOnTheTake();

    await user.click(closeButton(window));

    noWindow();
    expect(theQuestion()).toBeNull();
    expect(bridge.takesFixed).toBe(0);
    expect(bridge.commands).toEqual([]);
    expect(screen.getByText(NUDGE)).toBeTruthy();
    expect(nudgeButton()).toBeTruthy();
  });

  it("asks nothing when it is closed with Escape with nothing taught", async () => {
    const { bridge, window, user } = await openedOnTheTake();
    window.focus();

    await user.keyboard("{Escape}");

    noWindow();
    expect(theQuestion()).toBeNull();
    expect(bridge.takesFixed).toBe(0);
    expect(bridge.commands).toEqual([]);
  });

  it("asks nothing after only listening to a hit or renaming a sound", async () => {
    const { bridge, window, take, user } = await openedOnTheTake((fake) => {
      aTake(fake);
      fake.keptTaughtSounds(() => fake.soundTaught("snare", [{ phrase: null, seconds: null }]));
    });
    await user.click(within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }));
    await user.dblClick(await within(window).findByText("Snare · blue"));
    await user.type(within(window).getByRole("textbox", { name: "Name for Snare · blue" }), "!{Enter}");
    await waitFor(() => expect(bridge.taughtSoundsKept[0].name).toBe("Snare · blue!"));

    await user.click(closeButton(window));

    noWindow();
    expect(theQuestion()).toBeNull();
  });

  it("after a hit of the take was taught, asks whether to apply it to the take, in the user's words", async () => {
    const { question, bridge } = await taughtThenAskedToClose();

    expect(within(question).getByText(APPLY_QUESTION)).toBeTruthy();
    expect(within(question).getByText(APPLY_CHANGES)).toBeTruthy();
    expect(within(question).getAllByRole("button").map((button) => button.textContent)).toEqual(["Apply", "Don't Apply"]);
    expect(bridge.takesFixed).toBe(0);
    expect(question.closest("[inert]")).toBeNull();
    expect(screen.getByLabelText("Piano roll").closest("[inert]")).not.toBeNull();
  });

  it("starts the keyboard on Apply, which Undo takes back, so Return applies", async () => {
    const { question, bridge, user } = await taughtThenAskedToClose();
    expect(document.activeElement).toBe(within(question).getByRole("button", { name: "Apply" }));

    await user.keyboard("{Enter}");

    await waitFor(() => expect(bridge.takesFixed).toBe(1));
    expect(theQuestion()).toBeNull();
    noWindow();
  });

  it("on Apply matches the take again, shows the project that gives, and takes the nudge away", async () => {
    const { question, bridge, user } = await taughtThenAskedToClose((fake) => {
      aTake(fake);
      fake.takeFixedGives = { ...drums, tempoBpm: 97 };
    });

    await user.click(within(question).getByRole("button", { name: "Apply" }));

    await waitFor(() => expect(bridge.takesFixed).toBe(1));
    await waitFor(() => expect((screen.getByLabelText("Tempo") as HTMLInputElement).value).toBe("97"));
    noWindow();
    expect(nudgeButton()).toBeNull();
    expect(screen.queryByText(NUDGE)).toBeNull();
  });

  it("on Don't Apply leaves the take's notes exactly as they were, closes, and takes the nudge away", async () => {
    const { question, bridge, user } = await taughtThenAskedToClose((fake) => {
      aTake(fake);
      fake.takeFixedGives = { ...drums, tempoBpm: 97 };
    });

    await user.click(within(question).getByRole("button", { name: "Don't Apply" }));

    expect(bridge.takesFixed).toBe(0);
    expect(bridge.commands).toEqual([]);
    expect((screen.getByLabelText("Tempo") as HTMLInputElement).value).toBe(String(drums.tempoBpm));
    expect(theQuestion()).toBeNull();
    noWindow();
    expect(nudgeButton()).toBeNull();
  });

  it("on Escape puts the question away and goes back to the window, with nothing decided", async () => {
    const { window, bridge, user } = await taughtThenAskedToClose();

    await user.keyboard("{Escape}");

    expect(theQuestion()).toBeNull();
    expect(screen.getByRole("dialog", { name: TEACH_YOUR_SOUNDS })).toBe(window);
    expect(bridge.takesFixed).toBe(0);
    expect(nudgeButton()).toBeTruthy();
    await waitFor(() => expect(document.activeElement).toBe(window));

    await user.click(closeButton(window));
    expect(theQuestion()).not.toBeNull();
  });

  it("still asks when the nudge's button is pressed again after a hit was taught", async () => {
    const { window, take, user } = await openedOnTheTake();
    await teachTheUnclearHit(take, user);

    await user.click(nudgeButton()!);
    await user.click(closeButton(window));

    expect(theQuestion()).not.toBeNull();
  });

  it("asks too after a hit of the take was taught by dragging it to a drum", async () => {
    const { window, take, user } = await openedOnTheTake();

    dragged(within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }), within(take).getByRole("group", { name: "Snare" }));
    await within(take).findByRole("button", { name: "Hit 3, Snare" });
    await user.click(closeButton(window));

    expect(theQuestion()).not.toBeNull();
  });

  it("asks too after a taught sound was moved to another drum while the take shows", async () => {
    const { bridge, window, user } = await openedOnTheTake((fake) => {
      aTake(fake);
      fake.keptTaughtSounds(() => fake.soundTaught("kick", [{ phrase: 1, seconds: 0 }]));
    });
    const sounds = within(window).getByRole("tabpanel", { name: "Track" });

    dragged(await within(sounds).findByRole("button", { name: "Kick · blue, hit 1" }), within(sounds).getByRole("group", { name: "Low tom" }));
    await waitFor(() => expect(bridge.taughtSoundsKept[0].pad).toBe("low tom"));
    await user.click(closeButton(window));

    expect(theQuestion()).not.toBeNull();
  });

  it("titles the take and what SAW was taught as two different things", async () => {
    const { window } = await openedOnTheTake();

    expect(within(window).getAllByRole("heading", { level: 3 }).map((heading) => heading.textContent)).toEqual(["Your take on Drums", "What you taught SAW"]);
  });

  it("titles nothing as what SAW was taught when no take shows", async () => {
    const { window } = await openedFromTheMenu();

    expect(within(window).queryByRole("heading", { name: "What you taught SAW" })).toBeNull();
  });

  it("asks too after a recording was removed while the take shows", async () => {
    const { bridge, window, user } = await openedOnTheTake((fake) => {
      aTake(fake);
      fake.keptTaughtSounds(() => fake.soundTaught("kick", [{ phrase: 1, seconds: 0 }]));
    });

    await user.click(await within(window).findByRole("button", { name: "Remove Recording 1" }));
    await user.click(within(window).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(bridge.taughtRecordingsRemoved).toEqual([1]));
    await user.click(closeButton(window));

    expect(theQuestion()).not.toBeNull();
  });

  it("asks nothing after a hit SAW refused to teach", async () => {
    const { bridge, window, take, user } = await openedOnTheTake();
    bridge.teachTakeHit = async () => {
      throw new Error("That hit is no longer in the take");
    };
    within(take).getByRole("button", { name: "Hit 3, Kick, unclear" }).focus();
    await user.keyboard("{Shift>}{F10}{/Shift}");
    await user.click(screen.getByRole("menuitem", { name: "This hit is a Snare" }));
    await within(window).findByText("That hit is no longer in the take");

    await user.click(closeButton(window));

    noWindow();
    expect(theQuestion()).toBeNull();
  });

  it("asks nothing after a phrase taught in a window opened without the take", async () => {
    const { window, user } = await openedFromTheMenu((fake) => {
      aTake(fake);
      fake.phraseWillTeach = [{ pad: "kick", seconds: 0.2 }];
    });
    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
    await user.click(await within(window).findByRole("button", { name: "Stop" }));
    await within(window).findByText("Kick · blue");

    await user.click(closeButton(window));

    noWindow();
    expect(theQuestion()).toBeNull();
  });

  it("keeps the window and drops the drag on Escape while a hit is held", async () => {
    const { bridge, window, take, user } = await openedOnTheTake();
    const hit = within(take).getByRole("button", { name: "Hit 3, Kick, unclear" });
    fireEvent.pointerDown(hit, { button: 0 });
    hit.focus();

    await user.keyboard("{Escape}");
    fireEvent.pointerEnter(within(take).getByRole("group", { name: "Snare" }));
    fireEvent.pointerUp(within(take).getByRole("group", { name: "Snare" }));

    expect(await theWindow()).toBe(window);
    expect(bridge.takeHitsTaught).toEqual([]);
  });

  it("asks too after a phrase taught while the take shows", async () => {
    const { window, user } = await openedOnTheTake((fake) => {
      aTake(fake);
      fake.phraseWillTeach = [{ pad: "kick", seconds: 0.2 }];
    });
    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
    await user.click(await within(window).findByRole("button", { name: "Stop" }));
    await within(window).findByText("Kick · blue");

    await user.click(closeButton(window));

    expect(theQuestion()).not.toBeNull();
  });

  it("says so when applying changed nothing in the take", async () => {
    const { question, bridge, user } = await taughtThenAskedToClose();

    await user.click(within(question).getByRole("button", { name: "Apply" }));

    expect(await screen.findByText(NOTHING_IN_THE_TAKE_CHANGED)).toBeTruthy();
    expect(bridge.takesFixed).toBe(1);
  });

  it("says a refusal to apply", async () => {
    const { question, bridge, user } = await taughtThenAskedToClose();
    bridge.takeFixed = async () => {
      throw new Error("SAW could not apply what you taught to the take: the track is gone");
    };

    await user.click(within(question).getByRole("button", { name: "Apply" }));

    expect((await screen.findByRole("alert")).textContent).toBe("SAW could not apply what you taught to the take: the track is gone");
  });

  it("shows the take when the nudge is pressed with the window already open without one", async () => {
    const { bridge, user } = await openedFromTheMenu(aTake);
    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 4, unclear: 1 } }));

    await user.click(nudgeButton()!);

    const window = await theWindow();
    expect(await within(window).findByRole("region", { name: "Your take on Drums" })).toBeTruthy();
    expect(screen.getAllByRole("dialog", { name: TEACH_YOUR_SOUNDS })).toHaveLength(1);
  });
});

describe("the take in the Teach Your Sounds window when SAW's take changes under it", () => {
  const aNewTake = (fake: Fake) => {
    fake.takeKept = {
      track: "Drums",
      hits: [
        { seconds: 0, pad: "crash", sound: null, colour: null, unclear: false },
        { seconds: 0.5, pad: "snare", sound: null, colour: null, unclear: true },
      ],
    };
  };
  const hitsOf = (take: HTMLElement) => within(take).getAllByRole("button", { name: /^Hit \d/ }).map((hit) => hit.getAttribute("aria-label"));
  const theTake = (window: HTMLElement) => within(window).queryByRole("region", { name: "Your take on Drums" });

  it("shows the new take's hits after a beatbox take recorded with the window open, with nothing left to apply", async () => {
    const { bridge, window, take, user } = await openedOnTheTake();
    await teachTheUnclearHit(take, user);

    aNewTake(bridge);
    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 2, unclear: 1 } }));

    await waitFor(() => expect(hitsOf(theTake(window)!)).toEqual(["Hit 1, Crash", "Hit 2, Snare, unclear"]));
    await user.click(closeButton(window));
    noWindow();
    expect(theQuestion()).toBeNull();
  });

  it("keeps what was taught to apply after a keyboard take, which leaves the beatbox take as it was", async () => {
    const { bridge, window, take, user } = await openedOnTheTake();
    await teachTheUnclearHit(take, user);

    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: null }));
    await user.click(closeButton(window));

    expect(theQuestion()).not.toBeNull();
  });

  it("shows no take while a take is being recorded, so no hit of the last one can be taught as the new one's", async () => {
    const { bridge, window } = await openedOnTheTake();

    act(() => bridge.emitTransport({ playing: true, recording: true, countInBeat: null }));
    await waitFor(() => expect(theTake(window)).toBeNull());

    act(() => bridge.emitTransport({ playing: false, recording: false, countInBeat: null }));
    await waitFor(() => expect(theTake(window)).not.toBeNull());
  });

  it("lets go of the take, with nothing to apply, when another project opens", async () => {
    const { bridge, window, take, user } = await openedOnTheTake();
    await teachTheUnclearHit(take, user);
    bridge.pickedInOpenPanel = { name: "Other", project: { ...drums, tempoBpm: 77 } };
    bridge.takeKept = null;

    await act(async () => bridge.chooseFromFileMenu("open"));

    await waitFor(() => expect(theTake(window)).toBeNull());
    await user.click(closeButton(window));
    noWindow();
    expect(theQuestion()).toBeNull();
  });
});

describe("the words on the Teach Your Sounds window", () => {
  it("never say land, on a take or in the question", async () => {
    const { window, question } = await taughtThenAskedToClose();

    expect(window.textContent).not.toMatch(/\bland/i);
    expect(question.textContent).not.toMatch(/\bland/i);
    expect(window.textContent).toContain("When you close this window, SAW asks whether to apply what you taught to this take.");
  });
});

describe("the look of the Teach Your Sounds window", () => {
  it("is 960 px wide, less in a narrower SAW window, and scrolls inside when it is taller than SAW's window", () => {
    expect(WIDEST).toBe(960);
    expect(declares(".teach-window", "width", `min\\(${WIDEST}px, calc\\(100vw - 16px\\)\\)`)).toBe(true);
    expect(declares(".teach-window-body", "overflow", "auto")).toBe(true);
  });

  it("opens over the tracks and the piano roll, leaving the chat in view on a wide window, and whole on a narrow one", () => {
    expect(firstPlaceIn({ width: 1440, height: 900 })).toEqual({ left: 150, top: 40 });
    expect(firstPlaceIn({ width: 1200, height: 800 })).toEqual({ left: 150, top: 40 });
    expect(firstPlaceIn({ width: 1000, height: 640 })).toEqual({ left: 40, top: 40 });
    expect(firstPlaceIn({ width: 700, height: 480 })).toEqual({ left: 16, top: 40 });
  });

  it("marks the chosen of Track, Kit and Stacks by an edge, a fill and heavier words, not by a tint alone", async () => {
    const { window, user } = await openedFromTheMenu();
    await user.click(within(window).getByRole("tab", { name: "Kit" }));
    expect(within(window).getAllByRole("tab", { selected: true }).map((tab) => tab.textContent)).toEqual(["Kit"]);

    const chosen = rule('.teach-views > button[aria-selected="true"]');
    expect(chosen).toMatch(/\sborder-color:\s*var\(--accent\);/);
    expect(chosen).toMatch(/\sbackground:\s*var\(--lit-fill\);/);
    expect(chosen).toMatch(/\sfont-weight:\s*600;/);
  });

  it("draws the chosen view on a ground the contrast check holds a lit switch's words and the accent's edge to", () => {
    const ground = allRules().find(({ selectors }) => selectors.includes(".teach-window") && selectors.includes(".sound-window"))!;
    expect(ground.body).toMatch(/\sbackground:\s*var\(--surface-raised\);/);

    const groundsOf = (what: string) => CONTRAST_RULES.find((each) => each.what === what)!.grounds.map(stackName);
    expect(groundsOf("text on what you are working on")).toContain("--surface-raised under --accent at 22%");
    expect(groundsOf("the accent")).toContain("--surface-raised");
  });
});
