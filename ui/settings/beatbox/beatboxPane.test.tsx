import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "../../App";
import type { ProjectView } from "../../bridge";
import { createFakeBridge } from "../../testing/fakeBridge";
import { renderLoaded } from "../../testing/renderLoaded";
import { project, useFixedRollSize } from "../../testing/rollFixture";
import { MIC_REFUSED, NO_MICROPHONE } from "../../voiceNotices";
import { NOTHING_TAUGHT } from "./teaching";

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
  return { bridge, window, user };
}

const sounds = (window: HTMLElement) => within(window).queryAllByRole("listitem");
const padOf = (window: HTMLElement, name: string) => within(window).getByRole<HTMLSelectElement>("combobox", { name: `Pad for ${name}` });
const padsShown = (window: HTMLElement) => sounds(window).map((row) => within(row).getByRole<HTMLSelectElement>("combobox").value);

async function teachAPhrase(window: HTMLElement, user: ReturnType<typeof userEvent.setup>) {
  await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
  await user.click(await within(window).findByRole("button", { name: "Stop" }));
}

const taughtBoomTsPsh = (fake: Fake) => {
  fake.phraseWillTeach = ["kick", "closed hat", "snare"];
};

describe("the Beatbox pane", () => {
  it("with nothing taught says SAW uses its starting guesses", async () => {
    const { window } = await openBeatbox();

    expect(await within(window).findByText(NOTHING_TAUGHT)).toBeTruthy();
    expect(sounds(window)).toHaveLength(0);
  });

  it("shows a taught phrase's sounds, each on its pad with every pad to pick", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);

    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
    expect(bridge.teachingCalls).toEqual([null]);
    expect((await within(window).findByRole("status")).textContent).toMatch(/listening/i);
    await user.click(within(window).getByRole("button", { name: "Stop" }));

    await waitFor(() => expect(sounds(window).map((row) => row.getAttribute("aria-label"))).toEqual(["Sound 1", "Sound 2", "Sound 3"]));
    expect(padsShown(window)).toEqual(["kick", "closed hat", "snare"]);
    expect(within(padOf(window, "Sound 1")).getAllByRole("option").map((option) => option.textContent)).toEqual([
      "Kick",
      "Snare",
      "Clap",
      "Low tom",
      "Mid tom",
      "High tom",
      "Closed hat",
      "Open hat",
    ]);
    expect(within(window).queryByText(NOTHING_TAUGHT)).toBeNull();
  });

  it("plays a sound back", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    await teachAPhrase(window, user);

    await user.click(await within(window).findByRole("button", { name: "Play Sound 2" }));

    expect(bridge.taughtSoundsPlayed).toEqual([bridge.taughtSoundsKept[1].id]);
  });

  it("keeps a sound moved to another pad, and two sounds may share one", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    await teachAPhrase(window, user);
    await waitFor(() => expect(sounds(window)).toHaveLength(3));

    await user.selectOptions(padOf(window, "Sound 2"), "snare");

    await waitFor(() => expect(padsShown(window)).toEqual(["kick", "snare", "snare"]));
    expect(bridge.taughtSoundsKept.map((sound) => sound.pad)).toEqual(["kick", "snare", "snare"]);
  });

  it("keeps a sound deleted", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    await teachAPhrase(window, user);

    await user.click(await within(window).findByRole("button", { name: "Delete Sound 1" }));

    await waitFor(() => expect(padsShown(window)).toEqual(["closed hat", "snare"]));
    expect(bridge.taughtSoundsKept.map((sound) => sound.pad)).toEqual(["closed hat", "snare"]);
  });

  it("keeps more of one sound recorded, and nothing else can start while it listens", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    await teachAPhrase(window, user);
    const snare = bridge.taughtSoundsKept[2];

    await user.click(await within(window).findByRole("button", { name: "Record more of Sound 3" }));
    expect(bridge.teachingCalls).toEqual([null, snare.id]);
    await waitFor(() => expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Record a Phrase" }).disabled).toBe(true));
    expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Delete Sound 1" }).disabled).toBe(true);
    await user.click(within(window).getByRole("button", { name: "Stop recording more of Sound 3" }));

    await waitFor(() => expect(within(sounds(window)[2]).getByText("4 examples")).toBeTruthy());
    expect(bridge.taughtSoundsKept.map((sound) => sound.examples)).toEqual([1, 1, 4]);
    expect(sounds(window)).toHaveLength(3);
  });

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
    expect(within(window).getByRole("button", { name: "Record a Phrase" })).toBeTruthy();
  });

  it("says how to let SAW hear the mic when it was refused", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    bridge.stopTeaching = async () => ({ ended: "micRefused", taught: bridge.taughtView() });

    await teachAPhrase(window, user);

    expect((await within(window).findByRole("alert")).textContent).toBe(MIC_REFUSED);
  });

  it("shows why the taught sounds can't be read, and a change refused says so", async () => {
    const { window, user } = await openBeatbox((fake) => {
      fake.taughtSoundsKept = [{ id: 4, pad: "kick", examples: 2 }];
      fake.taughtSoundsRefused = "The taught sounds file is from a newer SAW";
    });

    expect(await within(window).findByText("The taught sounds file is from a newer SAW")).toBeTruthy();
    expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Record a Phrase" }).disabled).toBe(true);
    expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Record more of Sound 1" }).disabled).toBe(true);
    await user.click(within(window).getByRole("button", { name: "Delete Sound 1" }));
    await waitFor(() => expect(within(window).getAllByRole("alert")).toHaveLength(2));
  });

  it("lets go of the mic when Settings closes before listening has started", async () => {
    const { bridge, window, user } = await openBeatbox();
    let answer: (answered: "listening") => void = () => {};
    bridge.startTeaching = (moreOf) => {
      bridge.teachingCalls.push(moreOf);
      return new Promise((resolve) => {
        answer = resolve;
      });
    };
    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));
    await user.click(within(window).getByRole("button", { name: "Done" }));

    await act(async () => answer("listening"));

    expect(bridge.teachingCancelled).toBe(1);
  });

  it("says to stop recording first when a voice take has the mic", async () => {
    const { window, user } = await openBeatbox((fake) => {
      fake.teachingAnswer = "recording";
    });

    await user.click(within(window).getByRole("button", { name: "Record a Phrase" }));

    expect((await within(window).findByRole("alert")).textContent).toBe("Stop recording first: the mic is taking a take");
  });

  it("says so when more was recorded of a sound deleted meanwhile", async () => {
    const { bridge, window, user } = await openBeatbox(taughtBoomTsPsh);
    await teachAPhrase(window, user);
    await user.click(await within(window).findByRole("button", { name: "Record more of Sound 1" }));
    bridge.taughtSoundsKept = bridge.taughtSoundsKept.slice(1);

    await user.click(await within(window).findByRole("button", { name: "Stop recording more of Sound 1" }));

    expect((await within(window).findByRole("alert")).textContent).toBe("That sound was deleted, so nothing was added");
  });

  it("plays nothing while it listens, so the speakers stay out of the phrase", async () => {
    const { window, user } = await openBeatbox(taughtBoomTsPsh);
    await teachAPhrase(window, user);

    await user.click(await within(window).findByRole("button", { name: "Record more of Sound 1" }));

    await waitFor(() => expect(within(window).getByRole<HTMLButtonElement>("button", { name: "Play Sound 2" }).disabled).toBe(true));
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
    expect(within(window).getByRole("tab", { selected: true }).textContent).toBe("Beatbox");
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

  it("leaves Settings from the menu opening on General", async () => {
    const bridge = createFakeBridge(drums);
    await renderLoaded(<App bridge={bridge} />);
    const user = userEvent.setup();
    await act(async () => bridge.emitRecorded({ project: drums, leftOut: "", beatbox: { hits: 8, unclear: 3 } }));
    await user.click(screen.getByRole("button", { name: "Teach Your Sounds…" }));
    await user.click(screen.getByRole("button", { name: "Done" }));

    act(() => bridge.chooseSettingsFromMenu());

    const window = await screen.findByRole("dialog", { name: "Settings" });
    expect(within(window).getByRole("tab", { selected: true }).textContent).toBe("General");
  });
});
