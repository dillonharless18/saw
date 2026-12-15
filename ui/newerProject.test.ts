import { describe, expect, it } from "vitest";

import { emptyProject } from "./testing/fakeBridge";
import { isOlderThanShown, newerProjectOf } from "./newerProject";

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
});
