import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { useThemeVersion } from "./pianoRoll/useThemeVersion";
import { createFakeBridge } from "./testing/fakeBridge";
import { coloursStylesheet } from "./themes/coloursOnPage";
import { colourThemeLine, type ColourTheme } from "./themes/colourTheme";
import { coloursNamed, galleryColourTheme } from "./themes/gallery";
import { useColourTheme } from "./useColourTheme";

afterEach(cleanup);

const coloursOf = (name: string) => coloursStylesheet(galleryColourTheme(name)!.theme);
const onThePage = () => document.getElementById("saw-colours")?.textContent ?? null;
const named = () => document.documentElement.dataset.colourTheme;

function launched(kept: string) {
  const bridge = createFakeBridge();
  bridge.keptColourTheme = kept;
  const hook = renderHook(() => useColourTheme(bridge));
  return {
    bridge,
    tryOn: (name: string | null) => act(() => hook.result.current(name === null ? null : coloursNamed(name))),
    tryOnUnnamed: (theme: ColourTheme) => act(() => hook.result.current({ name: "Being made", says: "", theme })),
    unmount: hook.unmount,
  };
}

describe("the colour theme kept for SAW", () => {
  it("is on the page from launch, its colours for both sides and its name", async () => {
    launched("Sunset");

    await waitFor(() => expect(named()).toBe("Sunset"));
    expect(onThePage()).toBe(coloursOf("Sunset"));
  });

  it("puts nothing on the page when it is SAW's own: the stylesheet as built", async () => {
    const { bridge } = launched("SAW");
    await act(() => bridge.colourTheme());

    expect(onThePage()).toBeNull();
    expect(named()).toBeUndefined();
  });

  it("follows a change made anywhere, at once", async () => {
    const { bridge } = launched("Sunset");
    await waitFor(() => expect(named()).toBe("Sunset"));

    await act(() => bridge.setColourTheme("Midnight"));
    await waitFor(() => expect(onThePage()).toBe(coloursOf("Midnight")));
    expect(named()).toBe("Midnight");

    await act(() => bridge.setColourTheme("SAW"));
    expect(onThePage()).toBeNull();
  });

  it("shows SAW's own colours for a name this SAW does not know, and leaves what is kept alone", async () => {
    const { bridge } = launched("A theme a newer SAW made");
    await act(() => bridge.colourTheme());

    expect(onThePage()).toBeNull();
    expect(bridge.settingColourThemeCalls).toEqual([]);
    expect(bridge.keptColourTheme).toBe("A theme a newer SAW made");
  });

  it("may be one of yours, put on the page from its line, and follows a change to yours made anywhere", async () => {
    const bridge = createFakeBridge();
    bridge.yourColourThemesKept = [{ name: "Dusk", line: colourThemeLine(galleryColourTheme("Sunset")!.theme!) }];
    bridge.keptColourTheme = "Dusk";
    renderHook(() => useColourTheme(bridge));

    await waitFor(() => expect(named()).toBe("Dusk"));
    expect(onThePage()).toBe(coloursOf("Sunset"));

    await act(() => bridge.keepYourColourThemes({ themes: [{ name: "Dusk", line: colourThemeLine(galleryColourTheme("Forest")!.theme!) }], colourTheme: "Dusk" }));
    await waitFor(() => expect(onThePage()).toBe(coloursOf("Forest")));

    await act(() => bridge.keepYourColourThemes({ themes: [], colourTheme: "Dusk" }));
    expect(onThePage()).toBeNull();
  });

  it("is taken off the page when SAW's page goes", async () => {
    const { unmount } = launched("Sunset");
    await waitFor(() => expect(named()).toBe("Sunset"));

    unmount();

    expect(onThePage()).toBeNull();
    expect(named()).toBeUndefined();
  });
});

describe("a colour theme not yet worked out", () => {
  it("goes on the page for the side showing first, and for the other side a moment after, so a new theme costs one side's work at a time", async () => {
    const { tryOnUnnamed } = launched("SAW");
    const fresh = { ...galleryColourTheme("Ocean")!.theme!, accentHue: 111, noteHue: 271 };
    document.documentElement.dataset.theme = "light";

    tryOnUnnamed(fresh);

    expect(onThePage()).toBe(coloursStylesheet(fresh, ["light"]));
    await waitFor(() => expect(onThePage()).toBe(coloursStylesheet(fresh)));
    delete document.documentElement.dataset.theme;
  });
});

describe("trying a colour theme on", () => {
  it("shows it on the page without keeping it, and puts the kept one back after", async () => {
    const { bridge, tryOn } = launched("Sunset");
    await waitFor(() => expect(named()).toBe("Sunset"));

    tryOn("Forest");
    expect(onThePage()).toBe(coloursOf("Forest"));
    expect(named()).toBe("Forest");

    tryOn("SAW");
    expect(onThePage()).toBeNull();

    tryOn(null);
    expect(onThePage()).toBe(coloursOf("Sunset"));
    expect(bridge.settingColourThemeCalls).toEqual([]);
  });

  it("goes on showing the one tried on when another is kept from elsewhere, then shows that one", async () => {
    const { bridge, tryOn } = launched("Sunset");
    await waitFor(() => expect(named()).toBe("Sunset"));
    tryOn("Forest");

    await act(() => bridge.setColourTheme("Midnight"));
    expect(named()).toBe("Forest");

    tryOn(null);
    expect(named()).toBe("Midnight");
  });
});

describe("the piano roll's drawing", () => {
  it("is repainted each time the colour theme on the page changes", async () => {
    const { result } = renderHook(() => useThemeVersion());
    const { tryOn } = launched("SAW");
    const before = result.current;

    tryOn("Sunset");
    await waitFor(() => expect(result.current).toBe(before + 1));

    tryOn("Midnight");
    await waitFor(() => expect(result.current).toBe(before + 2));

    tryOn(null);
    await waitFor(() => expect(result.current).toBe(before + 3));
  });
});
