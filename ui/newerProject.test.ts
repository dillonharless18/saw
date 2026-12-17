import { describe, expect, it } from "vitest";

import { isOlderThanShown, newerProjectOf, projectToShow } from "./newerProject";
import { emptyProject, track } from "./testing/fakeBridge";

const edition = (n: number) => ({ ...emptyProject, edition: n });

describe("the project the window shows", () => {
  it("is the first one sent", () => {
    const first = edition(3);
    expect(newerProjectOf(null, first)).toBe(first);
  });

  it("stays when an older edition is sent after it", () => {
    const shown = edition(5);
    expect(newerProjectOf(shown, edition(4))).toBe(shown);
  });

  it("is a later edition when one is sent", () => {
    const later = edition(6);
    expect(newerProjectOf(edition(5), later)).toBe(later);
  });

  it("is the one sent when its edition is the same, as the page's own copies are", () => {
    const sent = { ...edition(5), unsaved: true };
    expect(newerProjectOf(edition(5), sent)).toBe(sent);
  });

  it("is never older than nothing shown", () => {
    expect(isOlderThanShown(null, edition(0))).toBe(false);
  });

  it("keeps the tracks that did not change as the same values, and shows the one that did", () => {
    const shown = { ...edition(5), tracks: [track(1, "Drums"), track(2, "Bass")] };
    const sent = { ...edition(6), tracks: [track(1, "Drums"), track(2, "Bass", { muted: true })] };
    const next = projectToShow(shown, sent);
    expect(next).toEqual(sent);
    expect(next.tracks[0]).toBe(shown.tracks[0]);
    expect(next.tracks[1]).not.toBe(shown.tracks[1]);
  });

  it("is a fresh value even when the one sent equals the one shown", () => {
    const shown = edition(5);
    const next = projectToShow(shown, structuredClone(shown));
    expect(next).not.toBe(shown);
    expect(next).toEqual(shown);
  });

  it("stays the very one shown when an older edition is sent", () => {
    const shown = edition(5);
    expect(projectToShow(shown, edition(4))).toBe(shown);
  });
});
