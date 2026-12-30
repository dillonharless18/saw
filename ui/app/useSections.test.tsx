import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { ProjectView } from "../bridge";
import { project } from "../testing/rollFixture";
import { useSections } from "./useSections";

const BAR = project.ticksPerBar;
const SONG_BARS = 16;
const whole: ProjectView = {
  ...project,
  lengthBars: SONG_BARS,
  lengthTicks: SONG_BARS * BAR,
  sections: [
    { id: 1, name: "Verse 1", kind: "verse", startTick: 0, endTick: 4 * BAR },
    { id: 2, name: "Tag", kind: "tag", startTick: 14 * BAR, endTick: 20 * BAR },
  ],
};

function wired() {
  const requestView = vi.fn();
  const letGoOfTheRest = vi.fn();
  const editOrSay = vi.fn(() => Promise.resolve(true));
  const { result } = renderHook(() => useSections({ whole, somethingElsePicked: false, letGoOfTheRest, editOrSay, requestView }));
  return { result, requestView, letGoOfTheRest, editOrSay };
}

describe("showing a section from the song map", () => {
  it("selects it and brings its bars into the piano roll", () => {
    const { result, requestView, letGoOfTheRest } = wired();

    act(() => result.current.actions.onShow(1));

    expect(result.current.selected).toBe(1);
    expect(letGoOfTheRest).toHaveBeenCalled();
    expect(requestView).toHaveBeenCalledWith({ startTick: 0, endTick: 4 * BAR });
  });

  it("brings in only the part of a section within the song", () => {
    const { result, requestView } = wired();

    act(() => result.current.actions.onShow(2));

    expect(requestView).toHaveBeenCalledWith({ startTick: 14 * BAR, endTick: 16 * BAR });
  });
});

describe("C on a selected section", () => {
  it("loops the section selected, and nothing when none is", () => {
    const { result, editOrSay } = wired();

    act(() => result.current.loopSelected());
    expect(editOrSay).not.toHaveBeenCalled();

    act(() => result.current.actions.onSelect(1));
    act(() => result.current.loopSelected());
    expect(editOrSay).toHaveBeenCalledWith({ type: "setCycle", startTick: 0, endTick: 4 * BAR }, "Could not loop the section");
  });
});
