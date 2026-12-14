import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { createFakeBridge } from "./testing/fakeBridge";
import { useThemeVersion } from "./pianoRoll/useThemeVersion";
import { useTheme } from "./useTheme";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function macosLooking(light: boolean) {
  const listeners = new Set<() => void>();
  const query = {
    matches: light,
    addEventListener: (_: string, listener: () => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
  };
  vi.stubGlobal("matchMedia", (asked: string) => (asked === "(prefers-color-scheme: light)" ? query : undefined));
  return {
    turn(nowLight: boolean) {
      query.matches = nowLight;
      listeners.forEach((listener) => listener());
    },
  };
}

const shown = () => document.documentElement.dataset.theme;

describe("System", () => {
  it("shows macOS's look and follows it while SAW runs", async () => {
    const macos = macosLooking(true);
    renderHook(() => useTheme(createFakeBridge()));
    await waitFor(() => expect(shown()).toBe("light"));

    act(() => macos.turn(false));

    expect(shown()).toBe("dark");
  });

  it("is left behind by Light or Dark, which hold whatever macOS does", async () => {
    const macos = macosLooking(true);
    const bridge = createFakeBridge();
    bridge.keptTheme = "dark";
    renderHook(() => useTheme(bridge));
    await waitFor(() => expect(shown()).toBe("dark"));

    act(() => macos.turn(false));
    act(() => macos.turn(true));

    expect(shown()).toBe("dark");
  });
});

describe("the page's theme", () => {
  it("is taken off the page when SAW's page goes", async () => {
    const { unmount } = renderHook(() => useTheme(createFakeBridge()));
    await waitFor(() => expect(shown()).toBe("dark"));

    unmount();

    expect(shown()).toBeUndefined();
  });

  it("repaints the piano roll's drawing each time it changes", async () => {
    const { result } = renderHook(() => useThemeVersion());
    const before = result.current;

    document.documentElement.dataset.theme = "light";

    await waitFor(() => expect(result.current).toBe(before + 1));
    delete document.documentElement.dataset.theme;
  });
});
