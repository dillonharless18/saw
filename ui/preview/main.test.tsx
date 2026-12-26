import { act, waitFor } from "@testing-library/react";
import type { Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import { coloursStylesheet } from "../themes/coloursOnPage";
import { galleryColourTheme } from "../themes/gallery";
import { useFixedRollSize } from "../testing/rollFixture";

// oxlint-disable-next-line react-hooks/rules-of-hooks -- a test setup helper named like a hook, not a React hook
useFixedRollSize();

const rootsThePageMade = vi.hoisted((): Root[] => []);

vi.mock("react-dom/client", async (real) => {
  const reactDom = await real<typeof import("react-dom/client")>();
  const createRoot: typeof reactDom.createRoot = (...args) => {
    const root = reactDom.createRoot(...args);
    rootsThePageMade.push(root);
    return root;
  };
  return { ...reactDom, createRoot, default: { ...reactDom, createRoot } };
});

const unmountWhatThePageMounted = () => act(() => rootsThePageMade.splice(0).forEach((root) => root.unmount()));

async function opened(address: string) {
  vi.resetModules();
  document.body.innerHTML = '<div id="root"></div>';
  delete document.body.dataset.scene;
  window.history.replaceState({}, "", address);
  await act(async () => {
    await import("./main");
  });
}

const coloursOnThePage = () => document.getElementById("saw-colours")?.textContent ?? null;

afterEach(() => {
  unmountWhatThePageMounted();
  document.getElementById("saw-colours")?.remove();
  delete document.documentElement.dataset.colourTheme;
  document.body.innerHTML = "";
  window.history.replaceState({}, "", "/");
});

describe("the preview's page", () => {
  it("opens a coloured scene with that colour theme kept, so SAW puts its colours on the page, and says when the scene is ready", async () => {
    await opened("/?scene=colours-sunset");
    await waitFor(() => expect(document.body.dataset.scene).toBe("ready"));
    expect(coloursOnThePage()).toBe(coloursStylesheet(galleryColourTheme("Sunset")!.theme));
    expect(document.documentElement.dataset.colourTheme).toBe("Sunset");
  });

  it("opens any other scene in SAW's own colours, with nothing put on the page", async () => {
    await opened("/?scene=lens");
    await waitFor(() => expect(document.body.dataset.scene).toBe("ready"));
    expect(coloursOnThePage()).toBeNull();
  });

  it("lists the scenes when none is asked for, and puts no colours on the page", async () => {
    await opened("/");
    expect(coloursOnThePage()).toBeNull();
    await waitFor(() => expect(document.querySelector("#root a")).not.toBeNull());
  });
});
