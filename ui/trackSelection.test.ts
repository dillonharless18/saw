import { describe, expect, it } from "vitest";

import { track } from "./testing/fakeBridge";
import { afterClick, howClicked, namesOfTracks, NO_TRACKS_CHOSEN, selectedTracks, type TrackSelection } from "./trackSelection";

const ORDER = [1, 2, 3, 4, 5];

const chosen = (ids: number[], anchor: number | null = ids.at(-1) ?? null): TrackSelection => ({ chosen: ids, anchor });

describe("which tracks are selected", () => {
  it("is the track showing when nothing more was chosen", () => {
    expect(selectedTracks(NO_TRACKS_CHOSEN, ORDER, 3)).toEqual([3]);
  });

  it("is none with no track showing", () => {
    expect(selectedTracks(NO_TRACKS_CHOSEN, ORDER, null)).toEqual([]);
  });

  it("is the chosen tracks in the list's order", () => {
    expect(selectedTracks(chosen([4, 2, 3]), ORDER, 3)).toEqual([2, 3, 4]);
  });

  it("drops a chosen track that is gone", () => {
    expect(selectedTracks(chosen([2, 9, 3]), ORDER, 3)).toEqual([2, 3]);
  });

  it("is only the track showing once a track outside the choice is shown", () => {
    expect(selectedTracks(chosen([2, 3]), ORDER, 5)).toEqual([5]);
  });
});

describe("a click on a track head", () => {
  it("selects only that track and shows it", () => {
    expect(afterClick(chosen([2, 3]), ORDER, 3, 5, "only")).toEqual({ selection: chosen([5]), show: 5 });
  });

  it("with ⇧ selects every track from the last one clicked to it, and keeps showing the track showing", () => {
    expect(afterClick(NO_TRACKS_CHOSEN, ORDER, 2, 4, "range")).toEqual({ selection: { chosen: [2, 3, 4], anchor: 2 }, show: 2 });
  });

  it("with ⇧ runs upwards as well, from the same first track each time", () => {
    const first = afterClick(NO_TRACKS_CHOSEN, ORDER, 3, 5, "range");
    const second = afterClick(first.selection, ORDER, first.show, 1, "range");

    expect(second).toEqual({ selection: { chosen: [1, 2, 3], anchor: 3 }, show: 3 });
  });

  it("with ⇧ shows the track clicked when the track showing falls outside the range", () => {
    expect(afterClick(chosen([2, 3, 4], 4), ORDER, 2, 5, "range")).toEqual({ selection: { chosen: [4, 5], anchor: 4 }, show: 5 });
  });

  it("with ⇧ ranges from the track showing once the last track clicked is gone", () => {
    expect(afterClick(chosen([2, 9], 9), ORDER, 2, 4, "range")).toEqual({ selection: { chosen: [2, 3, 4], anchor: 2 }, show: 2 });
  });

  it("with ⌘ adds the track to the selection, keeps showing the track showing, and starts the next range there", () => {
    const added = afterClick(NO_TRACKS_CHOSEN, ORDER, 1, 4, "toggle");

    expect(added).toEqual({ selection: { chosen: [1, 4], anchor: 4 }, show: 1 });
    expect(afterClick(added.selection, ORDER, 1, 5, "range").selection.chosen).toEqual([4, 5]);
  });

  it("with ⌘ takes a selected track out", () => {
    expect(afterClick(chosen([1, 3, 4]), ORDER, 1, 3, "toggle")).toEqual({ selection: { chosen: [1, 4], anchor: 3 }, show: 1 });
  });

  it("with ⌘ on the track showing takes it out and shows the first track still selected", () => {
    expect(afterClick(chosen([2, 3, 4]), ORDER, 3, 3, "toggle")).toEqual({ selection: { chosen: [2, 4], anchor: 3 }, show: 2 });
  });

  it("with ⌘ leaves the last selected track selected", () => {
    expect(afterClick(NO_TRACKS_CHOSEN, ORDER, 3, 3, "toggle")).toEqual({ selection: chosen([3]), show: 3 });
  });
});

describe("how a head was clicked", () => {
  it("is a range with ⇧, a toggle with ⌘, and only that track otherwise", () => {
    expect(howClicked({ shiftKey: true, metaKey: false })).toBe("range");
    expect(howClicked({ shiftKey: false, metaKey: true })).toBe("toggle");
    expect(howClicked({ shiftKey: true, metaKey: true })).toBe("toggle");
    expect(howClicked({ shiftKey: false, metaKey: false })).toBe("only");
  });
});

describe("the selected tracks' names", () => {
  it("are in the list's order", () => {
    expect(namesOfTracks([track(1, "Kick"), track(2, "Snare"), track(3, "Bass")], [3, 1])).toEqual(["Kick", "Bass"]);
  });
});
