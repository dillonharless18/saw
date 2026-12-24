import { afterEach, describe, expect, it } from "vitest";

import { nameTokensOnRoot, takeStyleOffRoot } from "./rootStyle";

const rootsStyle = () => document.documentElement.getAttribute("style");

afterEach(takeStyleOffRoot);

describe("theme tokens named on the page's root for a test", () => {
  it("each read back as its own name without the dashes, so a drawing call shows which token it used", () => {
    nameTokensOnRoot(["--surface", "--grid-bar-line"]);

    expect(document.documentElement.style.getPropertyValue("--surface")).toBe("surface");
    expect(document.documentElement.style.getPropertyValue("--grid-bar-line")).toBe("grid-bar-line");
  });

  it("are taken off leaving the root with no style attribute at all, not an empty one, as the next test file expects to find it", () => {
    nameTokensOnRoot(["--surface", "--grid-bar-line"]);

    takeStyleOffRoot();

    expect(rootsStyle()).toBeNull();
  });

  it("are taken off along with any other style a test put on the root itself", () => {
    nameTokensOnRoot(["--surface"]);
    document.documentElement.style.setProperty("--playhead", "set-in-the-test");

    takeStyleOffRoot();

    expect(rootsStyle()).toBeNull();
  });
});
