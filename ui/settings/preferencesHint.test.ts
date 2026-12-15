import { describe, expect, it } from "vitest";

import type { Preference } from "../bridge";
import { preferencesHint } from "./PreferencesList";

const fact = (text: string): Preference => ({ text, added: "2026-12-15" });

describe("the hint above the preferences", () => {
  it("says there is nothing yet when none are kept, remembering or not", () => {
    expect(preferencesHint([], true)).toBe("Nothing yet.");
    expect(preferencesHint([], false)).toBe("Nothing yet.");
  });

  it("says none are sent while remembering is off", () => {
    expect(preferencesHint([fact("Likes swung drums")], false)).toBe("Remembering is off: Claude is sent none of these. They are kept until you delete them.");
  });

  it("says nothing while remembering and every preference fits", () => {
    expect(preferencesHint([fact("Likes swung drums")], true)).toBeNull();
  });

  it("counts the oldest left out while remembering", () => {
    const many = Array.from({ length: 40 }, (_, at) => fact(`${at} ${"x".repeat(100)}`));

    expect(preferencesHint(many, true)).toMatch(/^The \d+ oldest are not sent: Claude is sent the newest that fit\.$/);
    expect(preferencesHint(many.slice(0, 17), true)).toBe("The 1 oldest is not sent: Claude is sent the newest that fit.");
  });
});
