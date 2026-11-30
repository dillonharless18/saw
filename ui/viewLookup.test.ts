import { describe, expect, it } from "vitest";

import type { ProjectView } from "./bridge";
import { clipOverBars, track } from "./testing/fakeBridge";
import { project } from "./testing/rollFixture";
import { NO_VIEW_CHANGE } from "./viewChange";
import { viewToPlan } from "./viewLookup";

const SYNTH = 1;
const BASS = 2;
const BAR = project.ticksPerBar;
const INTRO = 21;
const NO_CLIP_IN_THE_CORE = '"Bass" has no clip at bar 2. Its clip is bar 1.';
const withABassIntro: ProjectView = {
  ...project,
  tracks: [track(SYNTH, "Synth"), track(BASS, "Bass", { sound: "bass", clips: [clipOverBars(INTRO, "Intro", 1, 1, BAR)] })],
};

function coreAnswering() {
  const asked: { trackId: number; tick: number }[] = [];
  const clipAt = async (trackId: number, tick: number) => {
    asked.push({ trackId, tick });
    if (trackId === BASS && tick < BAR) return INTRO;
    throw NO_CLIP_IN_THE_CORE;
  };
  return { asked, clipAt };
}

describe("the view to plan from what Claude asks", () => {
  it("is what was asked, without asking the core, when no clip is to be selected", async () => {
    const { asked, clipAt } = coreAnswering();
    const change = { ...NO_VIEW_CHANGE, track: "Bass", select: { startBar: 1, endBar: 1 } };

    await expect(viewToPlan(change, withABassIntro, SYNTH, clipAt)).resolves.toEqual(change);
    expect(asked).toEqual([]);
  });

  it("selects the clip the core finds playing at the start of the bar asked for", async () => {
    const { asked, clipAt } = coreAnswering();

    const toPlan = await viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: { clipAtBar: 1 } }, withABassIntro, SYNTH, clipAt);

    expect(toPlan).toEqual({ ...NO_VIEW_CHANGE, track: "Bass", select: { clip: INTRO } });
    expect(asked).toEqual([{ trackId: BASS, tick: 0 }]);
  });

  it("says nothing was changed, in the core's own words, when the core has no clip there", async () => {
    const { clipAt } = coreAnswering();

    await expect(viewToPlan({ ...NO_VIEW_CHANGE, track: "Bass", select: { clipAtBar: 2 } }, withABassIntro, SYNTH, clipAt)).rejects.toThrow(
      `nothing was changed: ${NO_CLIP_IN_THE_CORE}`,
    );
  });
});
