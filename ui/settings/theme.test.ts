import { describe, expect, it } from "vitest";

import { shownTheme, THEME_AS_BUILT, THEME_LABELS, THEMES, themeAskedInWords } from "./theme";

describe("the theme", () => {
  it("is System, Light or Dark, System as built, which Settings calls Follow My Mac", () => {
    expect(THEMES.map((theme) => THEME_LABELS[theme])).toEqual(["Follow My Mac", "Light", "Dark"]);
    expect(THEME_AS_BUILT).toBe("system");
  });

  it("shows macOS's own look with System, and its own look otherwise", () => {
    expect(shownTheme("system", true)).toBe("light");
    expect(shownTheme("system", false)).toBe("dark");
    expect(shownTheme("light", false)).toBe("light");
    expect(shownTheme("dark", true)).toBe("dark");
  });

  it("tells Claude what it set", () => {
    expect(themeAskedInWords("dark")).toBe("SAW's brightness is set to Dark, kept for SAW as a whole and not an undo step");
    expect(themeAskedInWords("system")).toBe(
      "SAW's brightness is set to System, following macOS's light or dark appearance, kept for SAW as a whole and not an undo step",
    );
  });
});
